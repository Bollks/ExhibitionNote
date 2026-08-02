use exhibition_note_lib::domain::exhibition::CreateConfirmedExhibitionRequestDto;
use serde::Deserialize;
use std::collections::BTreeMap;

#[derive(Deserialize)]
struct Fixture {
    request: serde_json::Value,
    expected: Expected,
}

#[derive(Deserialize)]
struct Expected {
    accepted: bool,
    field: Option<String>,
    code: Option<String>,
}

fn fixture(contents: &str) -> Fixture {
    serde_json::from_str(contents).expect("fixture must be valid JSON")
}

#[test]
fn accepts_and_normalizes_all_valid_shared_fixtures() {
    for value in [
        fixture(include_str!(
            "../../contracts/fixtures/exhibitions/valid-range.json"
        )),
        fixture(include_str!(
            "../../contracts/fixtures/exhibitions/valid-single-day.json"
        )),
        fixture(include_str!(
            "../../contracts/fixtures/exhibitions/valid-unknown.json"
        )),
    ] {
        assert!(value.expected.accepted);
        let mut request: CreateConfirmedExhibitionRequestDto =
            serde_json::from_value(value.request).expect("valid fixture DTO must deserialize");
        request
            .validate_and_normalize()
            .expect("valid fixture must pass authoritative validation");
    }
}

#[test]
fn rejects_invalid_shared_fixtures_at_the_expected_field() {
    for value in [
        fixture(include_str!(
            "../../contracts/fixtures/exhibitions/invalid-date.json"
        )),
        fixture(include_str!(
            "../../contracts/fixtures/exhibitions/invalid-time-zone.json"
        )),
        fixture(include_str!(
            "../../contracts/fixtures/exhibitions/invalid-source-url.json"
        )),
    ] {
        assert!(!value.expected.accepted);
        let expected = BTreeMap::from([(
            value.expected.field.expect("invalid fixture field"),
            value.expected.code.expect("invalid fixture code"),
        )]);
        let mut request: CreateConfirmedExhibitionRequestDto =
            serde_json::from_value(value.request).expect("invalid value must still be a valid DTO");
        assert_eq!(request.validate_and_normalize().unwrap_err(), expected);
    }
}

#[test]
fn denies_unknown_fields_at_every_request_layer() {
    let mut value: serde_json::Value = serde_json::from_str(include_str!(
        "../../contracts/fixtures/exhibitions/valid-range.json"
    ))
    .unwrap();
    value["request"]["exhibition"]["unexpected"] = serde_json::json!(true);

    assert!(
        serde_json::from_value::<CreateConfirmedExhibitionRequestDto>(value["request"].clone())
            .is_err()
    );
}
