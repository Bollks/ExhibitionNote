#![allow(dead_code)] // This harness compiles the same source modules with their test-only constructor.

#[path = "../src/app_paths.rs"]
mod app_paths;
#[path = "../src/durable_fs.rs"]
mod durable_fs;
#[path = "../src/logging.rs"]
mod logging;

use app_paths::AppPaths;
use durable_fs::{DurableFs, StorageError};
use logging::{
    DiskLogSink, SafeEvent, SafeOperation, SafeResultCode, initialize_disk_sink_after_paths,
    sink_diagnostic_code,
};
use serde_json::Value;
use std::fs;
use std::fs::File;
use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use uuid::Uuid;

fn event(result_code: SafeResultCode) -> SafeEvent {
    SafeEvent {
        operation: SafeOperation::AppStart,
        elapsed_ms: 1,
        result_code,
        request_id: Uuid::now_v7(),
    }
}

#[test]
fn writes_only_json_lines_to_the_owned_logs_path() {
    let paths = AppPaths::from_test_root(
        std::env::temp_dir().join(format!("exhibition-note-log-test-{}", Uuid::now_v7())),
    );
    let sink = DiskLogSink::new(&paths).unwrap();
    sink.record(event(SafeResultCode::Ok)).unwrap();
    sink.flush().unwrap();
    let current = paths.logs().join("events.jsonl");
    assert!(current.exists());
    let body = fs::read_to_string(current).unwrap();
    assert!(
        body.lines()
            .all(|line| serde_json::from_str::<Value>(line).is_ok())
    );
    assert!(!paths.root().join("events.jsonl").exists());
}

#[test]
fn rotates_at_five_mib_and_never_logs_unreviewed_sentinel() {
    let paths = AppPaths::from_test_root(std::env::temp_dir().join(format!(
        "exhibition-note-log-rotation-test-{}",
        Uuid::now_v7()
    )));
    let sink = DiskLogSink::new(&paths).unwrap();
    let current = paths.logs().join("events.jsonl");
    File::create(&current)
        .unwrap()
        .set_len(5 * 1024 * 1024)
        .unwrap();
    sink.record(event(SafeResultCode::InternalError)).unwrap();
    sink.flush().unwrap();
    let names: Vec<_> = fs::read_dir(paths.logs())
        .unwrap()
        .map(|entry| entry.unwrap().file_name())
        .collect();
    assert!(
        names
            .iter()
            .all(|name| name == "events.jsonl" || name == "events.previous.jsonl")
    );
    assert_eq!(names.len(), 2);
    let combined = format!(
        "{}{}",
        fs::read_to_string(paths.logs().join("events.jsonl")).unwrap(),
        fs::read_to_string(paths.logs().join("events.previous.jsonl")).unwrap()
    );
    assert!(!combined.contains("SENTINEL_DO_NOT_LOG_0e7ca5"));
}

#[test]
fn initialization_failure_exposes_only_the_fixed_in_memory_diagnostic() {
    let root = std::env::temp_dir().join(format!(
        "exhibition-note-log-init-failure-{}",
        Uuid::now_v7()
    ));
    fs::create_dir_all(&root).unwrap();
    fs::write(root.join("logs"), b"not-a-directory").unwrap();
    let paths = AppPaths::from_test_root(root);

    initialize_disk_sink_after_paths(Ok(paths));

    assert_eq!(sink_diagnostic_code(), Some("safe_log_sink_unavailable"));
}

#[derive(Default)]
struct CountingDurableFs {
    flushes: AtomicUsize,
}

impl DurableFs for CountingDurableFs {
    fn flush_file(&self, _file: &File) -> Result<(), StorageError> {
        self.flushes.fetch_add(1, Ordering::SeqCst);
        Ok(())
    }

    fn publish_new(&self, _source: &Path, _destination: &Path) -> Result<(), StorageError> {
        Ok(())
    }

    fn replace_atomically(&self, _source: &Path, _destination: &Path) -> Result<(), StorageError> {
        Ok(())
    }
}

#[test]
fn synchronizes_error_events_and_orderly_shutdown_through_durable_fs() {
    let paths = AppPaths::from_test_root(
        std::env::temp_dir().join(format!("exhibition-note-log-sync-test-{}", Uuid::now_v7())),
    );
    let durable_fs = Arc::new(CountingDurableFs::default());
    let sink = DiskLogSink::with_durable_fs(&paths, durable_fs.clone()).unwrap();

    sink.record(event(SafeResultCode::InternalError)).unwrap();
    assert_eq!(durable_fs.flushes.load(Ordering::SeqCst), 1);
    sink.flush().unwrap();
    assert_eq!(durable_fs.flushes.load(Ordering::SeqCst), 2);
}
