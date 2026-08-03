use crate::domain::exhibition::DateKind;
use chrono::NaiveDate;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use uuid::Uuid;

pub const EXTRACTION_SCHEMA_VERSION: u32 = 1;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ExhibitionCandidateDto {
    #[serde(deserialize_with = "deserialize_nullable")]
    pub name: Option<String>,
    pub date_kind: DateKind,
    #[serde(deserialize_with = "deserialize_nullable")]
    pub start_date: Option<String>,
    #[serde(deserialize_with = "deserialize_nullable")]
    pub end_date_inclusive: Option<String>,
    #[serde(deserialize_with = "deserialize_nullable")]
    pub venue_name: Option<String>,
    #[serde(deserialize_with = "deserialize_nullable")]
    pub address: Option<String>,
    #[serde(deserialize_with = "deserialize_nullable")]
    pub opening_hours_text: Option<String>,
    #[serde(deserialize_with = "deserialize_nullable")]
    pub ticket_price_text: Option<String>,
    #[serde(deserialize_with = "deserialize_nullable")]
    pub notes: Option<String>,
    pub warnings: Vec<String>,
}

fn deserialize_nullable<'de, D, T>(deserializer: D) -> Result<Option<T>, D::Error>
where
    D: serde::Deserializer<'de>,
    T: Deserialize<'de>,
{
    Option::<T>::deserialize(deserializer)
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AnalyzeExhibitionTextResponseDto {
    pub request_id: Uuid,
    pub model: String,
    pub schema_version: u32,
    pub candidate: serde_json::Value,
}

impl ExhibitionCandidateDto {
    pub fn validate(&self) -> Result<(), BTreeMap<String, String>> {
        let mut errors = BTreeMap::new();
        validate_optional_length(&mut errors, "name", &self.name, 500);
        validate_optional_length(&mut errors, "venueName", &self.venue_name, 1_000);
        validate_optional_length(&mut errors, "address", &self.address, 1_000);
        validate_optional_length(
            &mut errors,
            "openingHoursText",
            &self.opening_hours_text,
            2_000,
        );
        validate_optional_length(
            &mut errors,
            "ticketPriceText",
            &self.ticket_price_text,
            2_000,
        );
        validate_optional_length(&mut errors, "notes", &self.notes, 5_000);
        if self.warnings.len() > 20
            || self
                .warnings
                .iter()
                .any(|warning| !(1..=500).contains(&warning.chars().count()))
        {
            errors.insert("warnings".into(), "invalid_warnings".into());
        }
        validate_dates(self, &mut errors);
        if errors.is_empty() {
            Ok(())
        } else {
            Err(errors)
        }
    }
}

fn validate_optional_length(
    errors: &mut BTreeMap<String, String>,
    field: &str,
    value: &Option<String>,
    maximum: usize,
) {
    if value
        .as_ref()
        .is_some_and(|value| value.chars().count() > maximum)
    {
        errors.insert(field.into(), "text_too_long".into());
    }
}

fn parse_date(value: &str) -> Option<NaiveDate> {
    NaiveDate::parse_from_str(value, "%Y-%m-%d")
        .ok()
        .filter(|parsed| parsed.format("%Y-%m-%d").to_string() == value)
}

fn validate_dates(value: &ExhibitionCandidateDto, errors: &mut BTreeMap<String, String>) {
    match value.date_kind {
        DateKind::Unknown => {
            if value.start_date.is_some() || value.end_date_inclusive.is_some() {
                errors.insert("startDate".into(), "dates_must_be_empty".into());
            }
        }
        DateKind::SingleDay | DateKind::Range => {
            let Some(start) = value.start_date.as_deref().and_then(parse_date) else {
                errors.insert("startDate".into(), "invalid_date".into());
                return;
            };
            let Some(end) = value.end_date_inclusive.as_deref().and_then(parse_date) else {
                errors.insert("endDateInclusive".into(), "invalid_date".into());
                return;
            };
            if value.date_kind == DateKind::SingleDay && start != end {
                errors.insert(
                    "endDateInclusive".into(),
                    "single_day_dates_must_match".into(),
                );
            }
            if value.date_kind == DateKind::Range && end < start {
                errors.insert("endDateInclusive".into(), "end_date_before_start".into());
            }
        }
    }
}
