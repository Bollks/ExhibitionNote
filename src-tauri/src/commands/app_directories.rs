use crate::error::CommandErrorDto;
use crate::state::AppState;
use tauri::State;

#[tauri::command]
pub async fn open_data_directory(state: State<'_, AppState>) -> Result<(), CommandErrorDto> {
    let services = state
        .ready()
        .await
        .map_err(|error| CommandErrorDto::unavailable(error.code))?;
    open_directory(services.paths.root())
}

#[tauri::command]
pub async fn open_backup_directory(state: State<'_, AppState>) -> Result<(), CommandErrorDto> {
    let services = state
        .ready()
        .await
        .map_err(|error| CommandErrorDto::unavailable(error.code))?;
    std::fs::create_dir_all(services.paths.backups())
        .map_err(|_| CommandErrorDto::persistence("directory_open_failed"))?;
    open_directory(services.paths.backups())
}

#[cfg(windows)]
fn open_directory(path: &std::path::Path) -> Result<(), CommandErrorDto> {
    std::process::Command::new("explorer.exe")
        .arg(path)
        .spawn()
        .map(|_| ())
        .map_err(|_| CommandErrorDto::persistence("directory_open_failed"))
}

#[cfg(not(windows))]
fn open_directory(_path: &std::path::Path) -> Result<(), CommandErrorDto> {
    Err(CommandErrorDto::unavailable("directory_open_unsupported"))
}
