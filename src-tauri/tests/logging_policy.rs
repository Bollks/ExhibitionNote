use exhibition_note_lib::logging::{SafeEvent, SafeOperation, SafeResultCode};
use serde_json::{Value, json};
use uuid::Uuid;

fn event(operation: SafeOperation, result_code: SafeResultCode) -> SafeEvent {
    SafeEvent {
        operation,
        elapsed_ms: 42,
        result_code,
        request_id: Uuid::parse_str("018f89f0-8904-7cc5-b824-2f540120f25f")
            .expect("fixture request ID must be a UUID"),
    }
}

#[test]
fn serializes_all_reviewed_operation_and_result_code_variants() {
    let operations = [
        (SafeOperation::AppStart, "app_start"),
        (SafeOperation::SecondInstance, "second_instance"),
        (SafeOperation::GetAppInfo, "get_app_info"),
    ];
    let result_codes = [
        (SafeResultCode::Ok, "ok"),
        (SafeResultCode::InvalidRequest, "invalid_request"),
        (SafeResultCode::InternalError, "internal_error"),
    ];

    for (operation, operation_name) in operations {
        for (result_code, result_name) in result_codes {
            let serialized = serde_json::to_value(event(operation, result_code))
                .expect("safe events must serialize");

            assert_eq!(
                serialized,
                json!({
                    "operation": operation_name,
                    "elapsed_ms": 42,
                    "result_code": result_name,
                    "request_id": "018f89f0-8904-7cc5-b824-2f540120f25f"
                })
            );
            assert_safe_field_allowlist(&serialized);
        }
    }
}

fn assert_safe_field_allowlist(serialized: &Value) {
    let object = serialized
        .as_object()
        .expect("safe event serialization must be an object");
    let forbidden = [
        "text",
        "content",
        "image",
        "authorization",
        "api_key",
        "path",
    ];

    for field in forbidden {
        assert!(
            !object.contains_key(field),
            "safe event must not expose a `{field}` field"
        );
    }
}
