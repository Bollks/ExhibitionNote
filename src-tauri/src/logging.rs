use crate::app_paths::AppPaths;
use crate::durable_fs::StorageError;
use serde::Serialize;
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::PathBuf;
use std::sync::{Mutex, OnceLock};
use uuid::Uuid;

const MAX_LOG_BYTES: u64 = 5 * 1024 * 1024;
const SINK_FAILURE_DIAGNOSTIC: &str = "safe_log_sink_unavailable";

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

#[derive(Debug)]
pub struct DiskLogSink {
    logs: PathBuf,
    current: PathBuf,
    previous: PathBuf,
    write_lock: Mutex<()>,
}

impl DiskLogSink {
    pub fn new(paths: &AppPaths) -> Result<Self, StorageError> {
        fs::create_dir_all(&paths.logs)?;
        Ok(Self {
            current: paths.logs.join("events.jsonl"),
            previous: paths.logs.join("events.previous.jsonl"),
            logs: paths.logs.clone(),
            write_lock: Mutex::new(()),
        })
    }

    /// The only disk logging input is the closed, reviewed `SafeEvent` enum record.
    pub fn record(&self, event: SafeEvent) -> Result<(), StorageError> {
        let encoded = serde_json::to_vec(&event)?;
        let mut line = encoded;
        line.push(b'\n');
        let _guard = self
            .write_lock
            .lock()
            .expect("log write mutex must not be poisoned");
        let length = fs::metadata(&self.current)
            .map(|metadata| metadata.len())
            .unwrap_or(0);
        if length > 0 && length.saturating_add(line.len() as u64) > MAX_LOG_BYTES {
            self.rotate()?;
        }
        let mut file = OpenOptions::new()
            .create(true)
            .append(true)
            .open(&self.current)?;
        file.write_all(&line)?;
        if matches!(event.result_code, SafeResultCode::InternalError) {
            file.flush()?;
        }
        Ok(())
    }

    pub fn flush(&self) -> Result<(), StorageError> {
        let _guard = self
            .write_lock
            .lock()
            .expect("log write mutex must not be poisoned");
        if self.current.exists() {
            OpenOptions::new()
                .append(true)
                .open(&self.current)?
                .flush()?;
        }
        Ok(())
    }

    fn rotate(&self) -> Result<(), StorageError> {
        debug_assert_eq!(self.current, self.logs.join("events.jsonl"));
        debug_assert_eq!(self.previous, self.logs.join("events.previous.jsonl"));
        if self.previous.exists() {
            fs::remove_file(&self.previous)?;
        }
        fs::rename(&self.current, &self.previous)?;
        Ok(())
    }
}

fn configured_sink() -> &'static Mutex<Option<DiskLogSink>> {
    static SINK: OnceLock<Mutex<Option<DiskLogSink>>> = OnceLock::new();
    SINK.get_or_init(|| Mutex::new(None))
}

fn sink_failed() -> &'static std::sync::atomic::AtomicBool {
    use std::sync::atomic::AtomicBool;
    static SINK_FAILED: AtomicBool = AtomicBool::new(false);
    &SINK_FAILED
}

pub fn initialize_disk_sink(paths: &AppPaths) -> Result<(), StorageError> {
    let sink = DiskLogSink::new(paths)?;
    *configured_sink()
        .lock()
        .expect("log sink mutex must not be poisoned") = Some(sink);
    Ok(())
}

pub fn flush_log_sink() {
    if let Some(sink) = configured_sink()
        .lock()
        .expect("log sink mutex must not be poisoned")
        .as_ref()
        && sink.flush().is_err()
    {
        sink_failed().store(true, std::sync::atomic::Ordering::Relaxed);
    }
}

pub fn sink_diagnostic_code() -> Option<&'static str> {
    sink_failed()
        .load(std::sync::atomic::Ordering::Relaxed)
        .then_some(SINK_FAILURE_DIAGNOSTIC)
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
    let write_result = configured_sink()
        .lock()
        .expect("log sink mutex must not be poisoned")
        .as_ref()
        .map(|sink| sink.record(event));
    if matches!(write_result, Some(Err(_))) {
        sink_failed().store(true, std::sync::atomic::Ordering::Relaxed);
    }
}
