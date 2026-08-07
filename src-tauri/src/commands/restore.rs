use crate::error::CommandErrorDto;
use crate::generation::startup::RecoveryReason;
use crate::services::restore::{self, RestoreError, RestoreResultDto};
use crate::state::{AppState, RuntimeMode};
use tauri::State;

#[tauri::command]
pub async fn restore_backup(
    state: State<'_, AppState>,
    file_name: String,
    data_loss_acknowledged: bool,
) -> Result<RestoreResultDto, CommandErrorDto> {
    if !data_loss_acknowledged {
        return Err(CommandErrorDto::business(
            "restore_confirmation_required",
            "请先确认恢复操作会替换当前数据。",
            false,
        ));
    }
    let services = state
        .ready()
        .await
        .map_err(|error| CommandErrorDto::unavailable(error.code))?;
    let result = restore::restore_backup(&services, &file_name)
        .await
        .map_err(map_error)?;
    *state.runtime.write().await = RuntimeMode::RecoveryRequired(RecoveryReason::RestartRequired);
    Ok(result)
}

fn map_error(error: RestoreError) -> CommandErrorDto {
    match error {
        RestoreError::InvalidSource => {
            CommandErrorDto::business("invalid_restore_source", "所选备份无法用于恢复。", false)
        }
        RestoreError::BackupFailed => CommandErrorDto::business(
            "pre_restore_backup_failed",
            "恢复前安全备份失败，当前数据未改动。",
            true,
        ),
        RestoreError::Persistence => CommandErrorDto::persistence("restore_failed"),
    }
}
