use crate::artifact::manifest::BackupKind;
use crate::error::CommandErrorDto;
use crate::services::backup::{self, BackupError, BackupSummaryDto};
use crate::state::AppState;
use tauri::State;

#[tauri::command]
pub async fn create_manual_backup(
    state: State<'_, AppState>,
) -> Result<BackupSummaryDto, CommandErrorDto> {
    let services = state
        .ready()
        .await
        .map_err(|error| CommandErrorDto::unavailable(error.code))?;
    backup::create_backup(&services, BackupKind::Manual)
        .await
        .map_err(map_error)
}

#[tauri::command]
pub async fn list_backups(
    state: State<'_, AppState>,
) -> Result<Vec<BackupSummaryDto>, CommandErrorDto> {
    let services = state
        .ready()
        .await
        .map_err(|error| CommandErrorDto::unavailable(error.code))?;
    backup::list_backups(&services).map_err(map_error)
}

#[tauri::command]
pub async fn verify_backup(
    state: State<'_, AppState>,
    file_name: String,
) -> Result<BackupSummaryDto, CommandErrorDto> {
    let services = state
        .ready()
        .await
        .map_err(|error| CommandErrorDto::unavailable(error.code))?;
    backup::verify_named_backup(&services, &file_name).map_err(map_error)
}

#[tauri::command]
pub async fn delete_backup(
    state: State<'_, AppState>,
    file_name: String,
) -> Result<(), CommandErrorDto> {
    let services = state
        .ready()
        .await
        .map_err(|error| CommandErrorDto::unavailable(error.code))?;
    backup::delete_named_backup(&services, &file_name).map_err(map_error)
}

pub fn map_error(error: BackupError) -> CommandErrorDto {
    match error {
        BackupError::AlreadyRunning => {
            CommandErrorDto::business("backup_already_running", "已有备份任务正在运行。", false)
        }
        BackupError::InvalidName => {
            CommandErrorDto::business("invalid_backup_name", "备份文件名无效。", false)
        }
        BackupError::InvalidArchive => {
            CommandErrorDto::business("invalid_backup", "备份校验失败。", false)
        }
        BackupError::Persistence => CommandErrorDto::persistence("backup_failed"),
    }
}
