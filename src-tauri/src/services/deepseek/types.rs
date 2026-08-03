use serde::{Deserialize, Serialize};

#[derive(Debug, Serialize)]
pub struct ChatRequest<'a> {
    pub model: &'a str,
    pub thinking: Thinking,
    pub response_format: ResponseFormat,
    pub temperature: u8,
    pub max_tokens: u32,
    pub stream: bool,
    pub messages: Vec<Message<'a>>,
}

#[derive(Debug, Serialize)]
pub struct Thinking {
    pub r#type: &'static str,
}

#[derive(Debug, Serialize)]
pub struct ResponseFormat {
    pub r#type: &'static str,
}

#[derive(Debug, Serialize)]
pub struct Message<'a> {
    pub role: &'static str,
    pub content: &'a str,
}

#[derive(Debug, Deserialize)]
pub struct ChatResponse {
    pub choices: Vec<Choice>,
    pub system_fingerprint: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct Choice {
    pub finish_reason: Option<String>,
    pub message: ResponseMessage,
}

#[derive(Debug, Deserialize)]
pub struct ResponseMessage {
    pub content: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct ModelsResponse {
    pub data: Vec<ModelItem>,
}

#[derive(Debug, Deserialize)]
pub struct ModelItem {
    pub id: String,
}
