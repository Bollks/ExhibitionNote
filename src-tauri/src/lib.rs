pub mod app_paths;
pub mod commands;
pub mod durable_fs;
pub mod error;
pub mod generation;
pub mod logging;
pub mod single_instance;

use app_paths::AppPaths;
use logging::{
    SafeEvent, SafeOperation, SafeResultCode, flush_log_sink, initialize_disk_sink, log_safe_event,
};
use std::time::Instant;
use tauri::Manager;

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
        .setup(|app| {
            if let Ok(paths) = AppPaths::from_app_handle(app.handle()) {
                let _ = initialize_disk_sink(&paths);
            }
            log_safe_event(SafeEvent {
                operation: SafeOperation::AppStart,
                elapsed_ms: 0,
                result_code: SafeResultCode::Ok,
                request_id: uuid::Uuid::now_v7(),
            });
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![commands::app::get_app_info])
        .build(tauri::generate_context!())
        .expect("error while building ExhibitionNote")
        .run(|_, event| {
            if matches!(event, tauri::RunEvent::Exit) {
                flush_log_sink();
            }
        });
}
