use crate::db::settings_repository::{
    AppSettingsDto, SettingsRepositoryError, UpdateAppSettingsRequestDto,
    get_app_settings as read_settings, update_app_settings as persist_settings,
};
use crate::error::CommandErrorDto;
use crate::state::AppState;
use tauri::State;

#[tauri::command]
pub async fn get_app_settings(
    state: State<'_, AppState>,
) -> Result<AppSettingsDto, CommandErrorDto> {
    let services = state
        .ready()
        .await
        .map_err(|error| CommandErrorDto::unavailable(error.code))?;
    read_settings(&services.database).await.map_err(map_error)
}

#[tauri::command]
pub async fn update_app_settings(
    state: State<'_, AppState>,
    request: UpdateAppSettingsRequestDto,
) -> Result<AppSettingsDto, CommandErrorDto> {
    let services = state
        .ready()
        .await
        .map_err(|error| CommandErrorDto::unavailable(error.code))?;
    persist_settings(&services.database, &services.write_gate, request)
        .await
        .map_err(map_error)
}

fn map_error(error: SettingsRepositoryError) -> CommandErrorDto {
    match error {
        SettingsRepositoryError::Validation(fields) => CommandErrorDto::validation(fields),
        SettingsRepositoryError::InvalidStoredSettings => {
            CommandErrorDto::unavailable("invalid_stored_settings")
        }
        SettingsRepositoryError::Persistence => {
            CommandErrorDto::persistence("settings_persistence_failed")
        }
    }
}
