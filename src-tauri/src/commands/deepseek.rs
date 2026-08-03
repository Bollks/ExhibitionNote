use crate::db::settings_repository::get_app_settings;
use crate::domain::extraction::EXTRACTION_SCHEMA_VERSION;
use crate::error::CommandErrorDto;
use crate::security::CredentialManager;
use crate::services::deepseek::DeepSeekRuntime;
use crate::services::deepseek::client::DeepSeekError;
use crate::state::AppState;
use chrono::Utc;
use chrono_tz::Tz;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::time::Instant;
use tauri::State;
use uuid::Uuid;

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AnalyzeExhibitionTextRequestDto {
    pub text: String,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AnalyzeExhibitionTextResponseDto {
    pub request_id: Uuid,
    pub receipt_id: Uuid,
    pub model: String,
    pub system_fingerprint: Option<String>,
    pub attempt_count: u8,
    pub schema_version: u32,
    pub candidate: serde_json::Value,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DeepSeekConnectionStatusDto {
    pub model: String,
    pub available: bool,
}

#[tauri::command]
pub async fn analyze_exhibition_text(
    state: State<'_, AppState>,
    credentials: State<'_, CredentialManager>,
    deepseek: State<'_, DeepSeekRuntime>,
    request: AnalyzeExhibitionTextRequestDto,
) -> Result<AnalyzeExhibitionTextResponseDto, CommandErrorDto> {
    let services = state
        .ready()
        .await
        .map_err(|error| CommandErrorDto::unavailable(error.code))?;
    let settings = get_app_settings(&services.database)
        .await
        .map_err(|_| CommandErrorDto::unavailable("invalid_stored_settings"))?;
    let key = credentials
        .store()
        .get_deepseek_api_key()
        .map_err(|_| CommandErrorDto::persistence("credential_store_failed"))?
        .ok_or_else(|| CommandErrorDto::unavailable("deepseek_api_key_missing"))?;
    let key_text = std::str::from_utf8(key.as_bytes())
        .map_err(|_| CommandErrorDto::persistence("credential_store_failed"))?;
    let request_id = Uuid::now_v7();
    let time_zone = settings
        .default_time_zone
        .parse::<Tz>()
        .map_err(|_| CommandErrorDto::unavailable("invalid_stored_settings"))?;
    let current_date = Utc::now().with_timezone(&time_zone).date_naive();
    let result = deepseek
        .client
        .analyze(
            key_text,
            &settings.deepseek_model,
            &request.text,
            current_date,
            &settings.default_time_zone,
        )
        .await
        .map_err(map_error)?;
    let source_hash: [u8; 32] = Sha256::digest(request.text.as_bytes()).into();
    let receipt_id = deepseek
        .receipts
        .issue(
            request_id,
            settings.deepseek_model.clone(),
            EXTRACTION_SCHEMA_VERSION,
            source_hash,
            Instant::now(),
        )
        .map_err(|_| CommandErrorDto::unavailable("deepseek_receipt_capacity"))?;
    Ok(AnalyzeExhibitionTextResponseDto {
        request_id,
        receipt_id,
        model: settings.deepseek_model,
        system_fingerprint: result.system_fingerprint,
        attempt_count: result.attempt_count,
        schema_version: EXTRACTION_SCHEMA_VERSION,
        candidate: result.candidate,
    })
}

#[tauri::command]
pub async fn test_deepseek_connection(
    state: State<'_, AppState>,
    credentials: State<'_, CredentialManager>,
    deepseek: State<'_, DeepSeekRuntime>,
) -> Result<DeepSeekConnectionStatusDto, CommandErrorDto> {
    let services = state
        .ready()
        .await
        .map_err(|error| CommandErrorDto::unavailable(error.code))?;
    let settings = get_app_settings(&services.database)
        .await
        .map_err(|_| CommandErrorDto::unavailable("invalid_stored_settings"))?;
    let key = credentials
        .store()
        .get_deepseek_api_key()
        .map_err(|_| CommandErrorDto::persistence("credential_store_failed"))?
        .ok_or_else(|| CommandErrorDto::unavailable("deepseek_api_key_missing"))?;
    let key_text = std::str::from_utf8(key.as_bytes())
        .map_err(|_| CommandErrorDto::persistence("credential_store_failed"))?;
    let available = deepseek
        .client
        .model_available(key_text, &settings.deepseek_model)
        .await
        .map_err(map_error)?;
    Ok(DeepSeekConnectionStatusDto {
        model: settings.deepseek_model,
        available,
    })
}

fn map_error(error: DeepSeekError) -> CommandErrorDto {
    let message = match error {
        DeepSeekError::Unauthorized => "API Key 无效。",
        DeepSeekError::InvalidInput => "请粘贴需要分析的展览文字。",
        DeepSeekError::InvalidResponse | DeepSeekError::EmptyResponse => {
            "DeepSeek 返回的信息格式无效。"
        }
        DeepSeekError::ResponseTooLarge => "DeepSeek 返回的信息过大。",
        _ => "DeepSeek 暂时不可用。",
    };
    CommandErrorDto::business(
        error.code(),
        message,
        matches!(
            error,
            DeepSeekError::Network | DeepSeekError::Server | DeepSeekError::EmptyResponse
        ),
    )
}
