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
        message: "????????".into(),
        retryable: false,
        request_id: Uuid::parse_str("018f89f0-8904-7cc5-b824-2f540120f25f")
            .expect("fixture request ID must be a UUID"),
        field_errors: Some(BTreeMap::from([("name".into(), "???????".into())])),
    };

    assert_eq!(serde_json::to_value(error).unwrap(), expected);
}
