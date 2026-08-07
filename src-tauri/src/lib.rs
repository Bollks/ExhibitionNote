pub mod app_paths;
pub mod artifact;
pub mod clock;
pub mod commands;
pub mod db;
pub mod domain;
pub mod durable_fs;
pub mod error;
pub mod generation;
pub mod logging;
pub mod security;
pub mod services;
pub mod single_instance;
pub mod state;
pub mod transfer;
pub mod write_gate;

use app_paths::AppPaths;
use durable_fs::PlatformDurableFs;
use generation::startup::{RecoveryReason, reconcile_startup};
use logging::{
    SafeEvent, SafeOperation, SafeResultCode, flush_log_sink, initialize_disk_sink_after_paths,
    log_safe_event,
};
use std::time::Instant;
use tauri::Manager;

#[cfg(feature = "ocr")]
macro_rules! app_invoke_handler {
    () => {
        tauri::generate_handler![
            commands::app::get_app_info,
            commands::credentials::set_deepseek_api_key,
            commands::credentials::get_deepseek_credential_status,
            commands::credentials::clear_deepseek_api_key,
            commands::deepseek::analyze_exhibition_text,
            commands::deepseek::test_deepseek_connection,
            commands::exhibitions::create_confirmed_exhibition,
            commands::exhibitions::get_exhibition,
            commands::exhibitions::list_exhibitions,
            commands::exhibitions::list_calendar_exhibitions,
            commands::exhibitions::update_exhibition,
            commands::exhibitions::set_exhibition_lifecycle,
            commands::exhibitions::set_exhibition_archived,
            commands::exhibitions::delete_exhibition,
            commands::settings::get_app_settings,
            commands::settings::update_app_settings,
            commands::startup::get_startup_status,
            commands::backup::create_manual_backup,
            commands::backup::list_backups,
            commands::backup::verify_backup,
            commands::backup::delete_backup,
            commands::restore::restore_backup,
            commands::app_directories::open_data_directory,
            commands::app_directories::open_backup_directory,
            commands::transfer::export_json,
            commands::transfer::export_csv,
            commands::transfer::preview_import,
            commands::transfer::commit_import,
            commands::transfer::cancel_import,
            commands::attachments::stage_source_image,
            commands::attachments::discard_source_image_draft,
            commands::attachments::list_exhibition_source_images,
            commands::attachments::read_exhibition_attachment
        ]
    };
}

#[cfg(not(feature = "ocr"))]
macro_rules! app_invoke_handler {
    () => {
        tauri::generate_handler![
            commands::app::get_app_info,
            commands::credentials::set_deepseek_api_key,
            commands::credentials::get_deepseek_credential_status,
            commands::credentials::clear_deepseek_api_key,
            commands::deepseek::analyze_exhibition_text,
            commands::deepseek::test_deepseek_connection,
            commands::exhibitions::create_confirmed_exhibition,
            commands::exhibitions::get_exhibition,
            commands::exhibitions::list_exhibitions,
            commands::exhibitions::list_calendar_exhibitions,
            commands::exhibitions::update_exhibition,
            commands::exhibitions::set_exhibition_lifecycle,
            commands::exhibitions::set_exhibition_archived,
            commands::exhibitions::delete_exhibition,
            commands::settings::get_app_settings,
            commands::settings::update_app_settings,
            commands::startup::get_startup_status,
            commands::backup::create_manual_backup,
            commands::backup::list_backups,
            commands::backup::verify_backup,
            commands::backup::delete_backup,
            commands::restore::restore_backup,
            commands::app_directories::open_data_directory,
            commands::app_directories::open_backup_directory,
            commands::transfer::export_json,
            commands::transfer::export_csv,
            commands::transfer::preview_import,
            commands::transfer::commit_import,
            commands::transfer::cancel_import
        ]
    };
}

fn initialize_paths_and_logging(
    paths: Result<AppPaths, durable_fs::StorageError>,
) -> Result<AppPaths, RecoveryReason> {
    match paths {
        Ok(paths) => {
            initialize_disk_sink_after_paths(Ok(paths.clone()));
            Ok(paths)
        }
        Err(error) => {
            initialize_disk_sink_after_paths(Err(error));
            Err(RecoveryReason::StartupFailed)
        }
    }
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, _argv, _cwd| {
            let started_at = Instant::now();
            let result_code = match app.get_webview_window("main") {
                Some(window) => match single_instance::restore_main_window(&window) {
                    Ok(()) => SafeResultCode::Ok,
                    Err(_) => SafeResultCode::InternalError,
                },
                None => SafeResultCode::InternalError,
            };

            log_safe_event(SafeEvent {
                operation: SafeOperation::SecondInstance,
                elapsed_ms: started_at.elapsed().as_millis() as u64,
                result_code,
                request_id: uuid::Uuid::now_v7(),
            });
        }))
        .plugin(tauri_plugin_dialog::init())
        .setup(|app| {
            let runtime =
                match initialize_paths_and_logging(AppPaths::from_app_handle(app.handle())) {
                    Ok(paths) => {
                        match tauri::async_runtime::block_on(reconcile_startup(
                            &paths,
                            &PlatformDurableFs,
                        )) {
                            Ok(services) => {
                                state::RuntimeMode::Ready(std::sync::Arc::new(services))
                            }
                            Err(error) => state::RuntimeMode::RecoveryRequired(error.reason),
                        }
                    }
                    Err(reason) => state::RuntimeMode::RecoveryRequired(reason),
                };
            app.manage(state::AppState::new(runtime));
            app.manage(security::CredentialManager::production());
            app.manage(
                services::deepseek::DeepSeekRuntime::production()
                    .expect("DeepSeek HTTP client initialization failed"),
            );
            let scheduler_handle = app.handle().clone();
            tauri::async_runtime::spawn(async move {
                run_backup_scheduler(scheduler_handle).await;
            });
            log_safe_event(SafeEvent {
                operation: SafeOperation::AppStart,
                elapsed_ms: 0,
                result_code: SafeResultCode::Ok,
                request_id: uuid::Uuid::now_v7(),
            });
            Ok(())
        })
        .invoke_handler(app_invoke_handler!())
        .build(tauri::generate_context!())
        .expect("error while building ExhibitionNote")
        .run(|_, event| {
            if matches!(event, tauri::RunEvent::Exit) {
                flush_log_sink();
            }
        });
}

async fn run_backup_scheduler(app: tauri::AppHandle) {
    loop {
        let state = app.state::<state::AppState>();
        if let Ok(services) = state.ready().await {
            let now = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|value| value.as_millis() as i64)
                .unwrap_or(0);
            if services::backup::automatic_backup_due(&services, now).unwrap_or(false)
                && services::backup::create_backup(
                    &services,
                    artifact::manifest::BackupKind::Automatic,
                )
                .await
                .is_ok()
                && let Ok(settings) =
                    db::settings_repository::get_app_settings(&services.database).await
            {
                let policy = settings.backup_policy;
                let _ = services::backup::apply_retention(
                    &services,
                    usize::from(policy.daily_retention),
                    usize::from(policy.weekly_retention),
                    usize::from(policy.safety_retention),
                );
            }
        }
        tokio::time::sleep(std::time::Duration::from_secs(30 * 60)).await;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn path_resolution_failure_records_only_the_fixed_sink_diagnostic() {
        let result =
            initialize_paths_and_logging(Err(durable_fs::StorageError::app_path_unavailable()));

        assert_eq!(result.unwrap_err(), RecoveryReason::StartupFailed);
        assert_eq!(
            logging::sink_diagnostic_code(),
            Some("safe_log_sink_unavailable")
        );
    }
}
