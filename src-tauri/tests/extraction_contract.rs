use exhibition_note_lib::domain::extraction::ExhibitionCandidateDto;
use serde::Deserialize;

#[derive(Deserialize)]
struct Fixture {
    candidate: serde_json::Value,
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
fn accepts_valid_and_null_name_candidates() {
    for value in [
        fixture(include_str!(
            "../../contracts/fixtures/extraction/valid-candidate.json"
        )),
        fixture(include_str!(
            "../../contracts/fixtures/extraction/null-name-candidate.json"
        )),
    ] {
        assert!(value.expected.accepted);
        serde_json::from_value::<ExhibitionCandidateDto>(value.candidate)
            .expect("valid candidate shape")
            .validate()
            .expect("valid candidate rules");
    }
}

#[test]
fn rejects_missing_and_extra_candidate_keys() {
    for value in [
        fixture(include_str!(
            "../../contracts/fixtures/extraction/missing-key.json"
        )),
        fixture(include_str!(
            "../../contracts/fixtures/extraction/extra-key.json"
        )),
    ] {
        assert!(!value.expected.accepted);
        assert_eq!(value.expected.code.as_deref(), Some("invalid_shape"));
        assert!(serde_json::from_value::<ExhibitionCandidateDto>(value.candidate).is_err());
    }
}

#[test]
fn rejects_nonexistent_calendar_dates() {
    let value = fixture(include_str!(
        "../../contracts/fixtures/extraction/invalid-calendar-date.json"
    ));
    let candidate = serde_json::from_value::<ExhibitionCandidateDto>(value.candidate).unwrap();
    let errors = candidate.validate().unwrap_err();
    let field = value.expected.field.unwrap();
    assert_eq!(errors.get(&field), value.expected.code.as_ref());
}
