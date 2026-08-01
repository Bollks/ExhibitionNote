use exhibition_note_lib::error::CommandErrorDto;
use std::collections::BTreeMap;
use uuid::Uuid;

#[test]
fn serializes_the_shared_command_error_fixture() {
    let expected: serde_json::Value =
        serde_json::from_str(include_str!("../../contracts/fixtures/command-error.json"))
            .expect("shared fixture must be valid JSON");
    let error = CommandErrorDto {
        code: "validation_failed".into(),
        message: "请检查输入内容。".into(),
        retryable: false,
        request_id: Uuid::parse_str("018f89f0-8904-7cc5-b824-2f540120f25f")
            .expect("fixture request ID must be a UUID"),
        field_errors: Some(BTreeMap::from([("name".into(), "名称不能为空。".into())])),
    };

    assert_eq!(serde_json::to_value(error).unwrap(), expected);
}

#[test]
fn omits_field_errors_when_the_command_error_has_no_field_errors() {
    let error = CommandErrorDto {
        code: "internal_error".into(),
        message: "Unable to restore the main window.".into(),
        retryable: false,
        request_id: Uuid::parse_str("018f89f0-8904-7cc5-b824-2f540120f25f")
            .expect("fixture request ID must be a UUID"),
        field_errors: None,
    };

    let serialized = serde_json::to_value(error).expect("command error must serialize");

    assert!(serialized.get("fieldErrors").is_none());
}
