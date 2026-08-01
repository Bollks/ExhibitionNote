pub mod commands;
pub mod error;
pub mod logging;
pub mod single_instance;

use logging::{SafeEvent, SafeOperation, SafeResultCode, log_safe_event};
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
        .setup(|_| {
            log_safe_event(SafeEvent {
                operation: SafeOperation::AppStart,
                elapsed_ms: 0,
                result_code: SafeResultCode::Ok,
                request_id: uuid::Uuid::now_v7(),
            });
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![commands::app::get_app_info])
        .run(tauri::generate_context!())
        .expect("error while running ExhibitionNote");
}
