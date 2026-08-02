use crate::error::CommandErrorDto;
use crate::state::{AppState, RuntimeMode};
use serde::Serialize;
use tauri::State;

#[derive(Debug, Serialize)]
#[serde(tag = "mode", rename_all = "snake_case")]
pub enum StartupStatusDto {
    Ready {
        #[serde(rename = "generationId")]
        generation_id: String,
    },
    RecoveryRequired {
        reason: String,
    },
}

#[tauri::command]
pub async fn get_startup_status(
    state: State<'_, AppState>,
) -> Result<StartupStatusDto, CommandErrorDto> {
    Ok(match &*state.runtime.read().await {
        RuntimeMode::Ready(services) => StartupStatusDto::Ready {
            generation_id: services.generation.id.to_string(),
        },
        RuntimeMode::RecoveryRequired(reason) => StartupStatusDto::RecoveryRequired {
            reason: reason.code().to_owned(),
        },
    })
}
