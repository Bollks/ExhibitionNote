use crate::services::deepseek::prompt::{SYSTEM_PROMPT_V1, user_message};
use crate::services::deepseek::types::{
    ChatRequest, ChatResponse, Message, ModelsResponse, ResponseFormat, Thinking,
};
use chrono::NaiveDate;
use futures_util::StreamExt;
use reqwest::{Client, Response, StatusCode};
use serde_json::Value;
use std::time::Duration;

const MAX_RESPONSE_BYTES: usize = 2_097_152;
const ATTEMPT_TIMEOUT: Duration = Duration::from_secs(12);
const OUTER_TIMEOUT: Duration = Duration::from_secs(30);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DeepSeekError {
    InvalidInput,
    Unauthorized,
    DeterministicRequest,
    Network,
    Server,
    EmptyResponse,
    ResponseTooLarge,
    InvalidResponse,
}

impl DeepSeekError {
    pub const fn code(self) -> &'static str {
        match self {
            Self::InvalidInput => "invalid_exhibition_text",
            Self::Unauthorized => "deepseek_api_key_invalid",
            Self::DeterministicRequest => "deepseek_request_rejected",
            Self::Network => "deepseek_network_error",
            Self::Server => "deepseek_service_unavailable",
            Self::EmptyResponse => "invalid_model_output",
            Self::ResponseTooLarge => "deepseek_response_too_large",
            Self::InvalidResponse => "invalid_model_output",
        }
    }

    const fn retryable(self) -> bool {
        matches!(self, Self::Network | Self::Server | Self::EmptyResponse)
    }
}

#[derive(Debug)]
pub struct AnalysisResult {
    pub candidate: Value,
    pub system_fingerprint: Option<String>,
    pub attempt_count: u8,
}

pub struct DeepSeekClient {
    http: Client,
    base_url: String,
}

impl DeepSeekClient {
    pub fn production() -> Result<Self, DeepSeekError> {
        Self::new("https://api.deepseek.com")
    }

    pub fn new(base_url: &str) -> Result<Self, DeepSeekError> {
        let http = Client::builder()
            .connect_timeout(Duration::from_secs(5))
            .build()
            .map_err(|_| DeepSeekError::Network)?;
        Ok(Self {
            http,
            base_url: base_url.trim_end_matches('/').to_owned(),
        })
    }

    pub async fn analyze(
        &self,
        api_key: &str,
        model: &str,
        source_text: &str,
        current_date: NaiveDate,
        time_zone: &str,
    ) -> Result<AnalysisResult, DeepSeekError> {
        if source_text.chars().count() > 100_000 || source_text.trim().is_empty() {
            return Err(DeepSeekError::InvalidInput);
        }
        tokio::time::timeout(
            OUTER_TIMEOUT,
            self.analyze_inner(api_key, model, source_text, current_date, time_zone),
        )
        .await
        .map_err(|_| DeepSeekError::Network)?
    }

    async fn analyze_inner(
        &self,
        api_key: &str,
        model: &str,
        source_text: &str,
        current_date: NaiveDate,
        time_zone: &str,
    ) -> Result<AnalysisResult, DeepSeekError> {
        let user_content = user_message(source_text, current_date, time_zone)
            .map_err(|_| DeepSeekError::InvalidInput)?;
        for attempt in 1..=2 {
            let request = ChatRequest {
                model,
                thinking: Thinking { r#type: "disabled" },
                response_format: ResponseFormat {
                    r#type: "json_object",
                },
                temperature: 0,
                max_tokens: 2048,
                stream: false,
                messages: vec![
                    Message {
                        role: "system",
                        content: SYSTEM_PROMPT_V1,
                    },
                    Message {
                        role: "user",
                        content: &user_content,
                    },
                ],
            };
            let outcome =
                tokio::time::timeout(ATTEMPT_TIMEOUT, self.chat_attempt(api_key, &request)).await;
            match outcome {
                Ok(Ok((candidate, system_fingerprint))) => {
                    return Ok(AnalysisResult {
                        candidate,
                        system_fingerprint,
                        attempt_count: attempt,
                    });
                }
                Ok(Err((error, delay))) if error.retryable() && attempt == 1 => {
                    tokio::time::sleep(delay).await;
                }
                Ok(Err((error, _))) => return Err(error),
                Err(_) if attempt == 1 => {
                    tokio::time::sleep(Duration::from_millis(500)).await;
                }
                Err(_) => return Err(DeepSeekError::Network),
            }
        }
        Err(DeepSeekError::Network)
    }

    async fn chat_attempt(
        &self,
        api_key: &str,
        request: &ChatRequest<'_>,
    ) -> Result<(Value, Option<String>), (DeepSeekError, Duration)> {
        let response = self
            .http
            .post(format!("{}/chat/completions", self.base_url))
            .bearer_auth(api_key)
            .json(request)
            .send()
            .await
            .map_err(|_| (DeepSeekError::Network, Duration::from_millis(500)))?;
        if let Err(error) = classify_status(response.status()) {
            let delay = retry_delay(&response);
            return Err((error, delay));
        }
        let body = read_bounded(response)
            .await
            .map_err(|error| (error, Duration::from_millis(500)))?;
        let parsed: ChatResponse = serde_json::from_slice(&body)
            .map_err(|_| (DeepSeekError::InvalidResponse, Duration::from_millis(500)))?;
        let choice = parsed
            .choices
            .into_iter()
            .next()
            .ok_or((DeepSeekError::InvalidResponse, Duration::from_millis(500)))?;
        if choice.finish_reason.as_deref() != Some("stop") {
            return Err((DeepSeekError::InvalidResponse, Duration::from_millis(500)));
        }
        let content = choice
            .message
            .content
            .filter(|value| !value.trim().is_empty())
            .ok_or((DeepSeekError::EmptyResponse, Duration::from_millis(500)))?;
        let candidate: Value = serde_json::from_str(&content)
            .map_err(|_| (DeepSeekError::InvalidResponse, Duration::from_millis(500)))?;
        if !candidate.is_object() {
            return Err((DeepSeekError::InvalidResponse, Duration::from_millis(500)));
        }
        Ok((candidate, parsed.system_fingerprint))
    }

    pub async fn model_available(&self, api_key: &str, model: &str) -> Result<bool, DeepSeekError> {
        tokio::time::timeout(ATTEMPT_TIMEOUT, async {
            let response = self
                .http
                .get(format!("{}/models", self.base_url))
                .bearer_auth(api_key)
                .send()
                .await
                .map_err(|_| DeepSeekError::Network)?;
            classify_status(response.status())?;
            let body = read_bounded(response).await?;
            let parsed: ModelsResponse =
                serde_json::from_slice(&body).map_err(|_| DeepSeekError::InvalidResponse)?;
            Ok(parsed.data.iter().any(|item| item.id == model))
        })
        .await
        .map_err(|_| DeepSeekError::Network)?
    }
}

fn retry_delay(response: &Response) -> Duration {
    response
        .headers()
        .get(reqwest::header::RETRY_AFTER)
        .and_then(|value| value.to_str().ok())
        .and_then(|value| value.parse::<u64>().ok())
        .map(|seconds| Duration::from_secs(seconds.min(5)))
        .unwrap_or(Duration::from_millis(500))
}

fn classify_status(status: StatusCode) -> Result<(), DeepSeekError> {
    if status.is_success() {
        Ok(())
    } else if matches!(status, StatusCode::UNAUTHORIZED | StatusCode::FORBIDDEN) {
        Err(DeepSeekError::Unauthorized)
    } else if status == StatusCode::TOO_MANY_REQUESTS || status.is_server_error() {
        Err(DeepSeekError::Server)
    } else {
        Err(DeepSeekError::DeterministicRequest)
    }
}

async fn read_bounded(response: Response) -> Result<Vec<u8>, DeepSeekError> {
    if response
        .content_length()
        .is_some_and(|length| length > MAX_RESPONSE_BYTES as u64)
    {
        return Err(DeepSeekError::ResponseTooLarge);
    }
    let mut body = Vec::new();
    let mut stream = response.bytes_stream();
    while let Some(chunk) = stream.next().await {
        let chunk = chunk.map_err(|_| DeepSeekError::Network)?;
        let size = body
            .len()
            .checked_add(chunk.len())
            .ok_or(DeepSeekError::ResponseTooLarge)?;
        if size > MAX_RESPONSE_BYTES {
            return Err(DeepSeekError::ResponseTooLarge);
        }
        body.extend_from_slice(&chunk);
    }
    Ok(body)
}
