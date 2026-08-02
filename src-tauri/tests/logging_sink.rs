use exhibition_note_lib::app_paths::AppPaths;
use exhibition_note_lib::logging::{DiskLogSink, SafeEvent, SafeOperation, SafeResultCode};
use serde_json::Value;
use std::fs;
use std::fs::File;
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
    let paths = AppPaths::from_root(
        std::env::temp_dir().join(format!("exhibition-note-log-test-{}", Uuid::now_v7())),
    );
    let sink = DiskLogSink::new(&paths).unwrap();
    sink.record(event(SafeResultCode::Ok)).unwrap();
    sink.flush().unwrap();
    let current = paths.logs.join("events.jsonl");
    assert!(current.exists());
    let body = fs::read_to_string(current).unwrap();
    assert!(
        body.lines()
            .all(|line| serde_json::from_str::<Value>(line).is_ok())
    );
    assert!(!paths.root.join("events.jsonl").exists());
}

#[test]
fn rotates_at_five_mib_and_never_logs_unreviewed_sentinel() {
    let paths = AppPaths::from_root(std::env::temp_dir().join(format!(
        "exhibition-note-log-rotation-test-{}",
        Uuid::now_v7()
    )));
    let sink = DiskLogSink::new(&paths).unwrap();
    let current = paths.logs.join("events.jsonl");
    File::create(&current)
        .unwrap()
        .set_len(5 * 1024 * 1024)
        .unwrap();
    sink.record(event(SafeResultCode::InternalError)).unwrap();
    sink.flush().unwrap();
    let names: Vec<_> = fs::read_dir(&paths.logs)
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
        fs::read_to_string(paths.logs.join("events.jsonl")).unwrap(),
        fs::read_to_string(paths.logs.join("events.previous.jsonl")).unwrap()
    );
    assert!(!combined.contains("SENTINEL_DO_NOT_LOG_0e7ca5"));
}
