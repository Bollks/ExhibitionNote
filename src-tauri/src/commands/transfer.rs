use crate::error::CommandErrorDto;
use crate::state::AppState;
use crate::transfer::{
    self, ConflictAction, ExportResultDto, ImportCommitResultDto, ImportKind,
    ImportSessionSummaryDto, TransferError,
};
use tauri::{AppHandle, State};
use tauri_plugin_dialog::DialogExt;
use uuid::Uuid;

#[tauri::command]
pub async fn export_json(
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<Option<ExportResultDto>, CommandErrorDto> {
    let services = ready(&state).await?;
    let Some(path) = app
        .dialog()
        .file()
        .add_filter("JSON", &["json"])
        .set_file_name("ExhibitionNote-export.json")
        .blocking_save_file()
        .and_then(|value| value.into_path().ok())
    else {
        return Ok(None);
    };
    transfer::export_json(&services, &path)
        .await
        .map(Some)
        .map_err(map_error)
}

#[tauri::command]
pub async fn export_csv(
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<Option<ExportResultDto>, CommandErrorDto> {
    let services = ready(&state).await?;
    let Some(path) = app
        .dialog()
        .file()
        .add_filter("CSV", &["csv"])
        .set_file_name("ExhibitionNote-export.csv")
        .blocking_save_file()
        .and_then(|value| value.into_path().ok())
    else {
        return Ok(None);
    };
    transfer::export_csv(&services, &path)
        .await
        .map(Some)
        .map_err(map_error)
}

#[tauri::command]
pub async fn preview_import(
    app: AppHandle,
    state: State<'_, AppState>,
    kind: ImportKind,
) -> Result<Option<ImportSessionSummaryDto>, CommandErrorDto> {
    let services = ready(&state).await?;
    let (label, extension) = match kind {
        ImportKind::Json => ("JSON", "json"),
        ImportKind::Csv => ("CSV", "csv"),
    };
    let Some(path) = app
        .dialog()
        .file()
        .add_filter(label, &[extension])
        .blocking_pick_file()
        .and_then(|value| value.into_path().ok())
    else {
        return Ok(None);
    };
    transfer::preview_import(&services, &services.import_sessions, kind, &path)
        .await
        .map(Some)
        .map_err(map_error)
}

#[tauri::command]
pub async fn commit_import(
    state: State<'_, AppState>,
    session_id: Uuid,
    conflict_action: ConflictAction,
) -> Result<ImportCommitResultDto, CommandErrorDto> {
    let services = ready(&state).await?;
    transfer::commit_import(
        &services,
        &services.import_sessions,
        session_id,
        conflict_action,
    )
    .await
    .map_err(map_error)
}

#[tauri::command]
pub async fn cancel_import(
    state: State<'_, AppState>,
    session_id: Uuid,
) -> Result<(), CommandErrorDto> {
    let services = ready(&state).await?;
    transfer::cancel_import(&services.import_sessions, session_id).map_err(map_error)
}

async fn ready(
    state: &State<'_, AppState>,
) -> Result<std::sync::Arc<crate::state::RuntimeServices>, CommandErrorDto> {
    state
        .ready()
        .await
        .map_err(|error| CommandErrorDto::unavailable(error.code))
}

fn map_error(error: TransferError) -> CommandErrorDto {
    match error {
        TransferError::InvalidFile => {
            CommandErrorDto::business("invalid_import_file", "导入文件格式无效。", false)
        }
        TransferError::TooLarge => {
            CommandErrorDto::business("transfer_too_large", "文件或记录数量超出限制。", false)
        }
        TransferError::TargetExists => CommandErrorDto::business(
            "export_target_exists",
            "目标文件已经存在，请选择新的文件名。",
            false,
        ),
        TransferError::SessionMissing => {
            CommandErrorDto::business("import_session_missing", "导入预览已经失效。", false)
        }
        TransferError::PreviewStale => CommandErrorDto::business(
            "import_preview_stale",
            "现有数据已变化，请重新预览。",
            false,
        ),
        TransferError::BackupFailed => CommandErrorDto::business(
            "pre_import_backup_failed",
            "导入前安全备份失败，未写入任何记录。",
            true,
        ),
        TransferError::Persistence => CommandErrorDto::persistence("transfer_failed"),
    }
}
