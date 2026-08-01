use serde::Serialize;
use uuid::Uuid;

#[derive(Clone, Copy, Debug, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum SafeOperation {
    AppStart,
    SecondInstance,
    GetAppInfo,
}

#[derive(Clone, Copy, Debug, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum SafeResultCode {
    Ok,
    InvalidRequest,
    InternalError,
}

#[derive(Debug, Serialize)]
pub struct SafeEvent {
    pub operation: SafeOperation,
    pub elapsed_ms: u64,
    pub result_code: SafeResultCode,
    pub request_id: Uuid,
}

/// Records only reviewed diagnostic metadata.
///
/// ```compile_fail
/// use exhibition_note_lib::logging::{log_safe_event, SafeEvent, SafeResultCode};
/// use uuid::Uuid;
///
/// log_safe_event(SafeEvent {
///     operation: "unreviewed text".to_owned(),
///     elapsed_ms: 0,
///     result_code: SafeResultCode::Ok,
///     request_id: Uuid::nil(),
/// });
/// ```
///
/// ```compile_fail
/// use exhibition_note_lib::logging::{log_safe_event, SafeEvent, SafeOperation};
/// use uuid::Uuid;
///
/// log_safe_event(SafeEvent {
///     operation: SafeOperation::AppStart,
///     elapsed_ms: 0,
///     result_code: "unreviewed result".to_owned(),
///     request_id: Uuid::nil(),
/// });
/// ```
pub fn log_safe_event(event: SafeEvent) {
    log::info!(target: "exhibition_note::safe_event", "{event:?}");
}
