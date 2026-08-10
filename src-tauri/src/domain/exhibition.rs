use chrono::NaiveDate;
use chrono_tz::Tz;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use url::Url;
use uuid::Uuid;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DateKind {
    Unknown,
    SingleDay,
    Range,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LifecycleStatus {
    Active,
    Cancelled,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CreatedVia {
    Manual,
    DeepseekConfirmed,
    JsonImport,
    CsvImport,
    PackageImport,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ConfirmedExhibitionInputDto {
    pub name: String,
    pub date_kind: DateKind,
    pub start_date: Option<String>,
    pub end_date_inclusive: Option<String>,
    pub time_zone: String,
    pub venue_name: Option<String>,
    pub address: Option<String>,
    pub opening_hours_text: Option<String>,
    pub ticket_price_text: Option<String>,
    pub original_text: String,
    pub source_url: Option<String>,
    pub notes: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(
    tag = "kind",
    rename_all = "snake_case",
    rename_all_fields = "camelCase",
    deny_unknown_fields
)]
pub enum CreationProvenanceDto {
    Manual,
    #[serde(rename = "deepseek")]
    DeepSeek {
        receipt_id: Uuid,
    },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CreateConfirmedExhibitionRequestDto {
    pub exhibition: ConfirmedExhibitionInputDto,
    pub provenance: CreationProvenanceDto,
    pub source_image_draft_ids: Vec<Uuid>,
}

impl CreateConfirmedExhibitionRequestDto {
    pub fn validate_and_normalize(&mut self) -> Result<(), BTreeMap<String, String>> {
        let mut errors = self
            .exhibition
            .validate_and_normalize()
            .err()
            .unwrap_or_default();
        #[cfg(not(feature = "ocr"))]
        if !self.source_image_draft_ids.is_empty() {
            errors.insert("sourceImageDraftIds".into(), "ocr_not_enabled".into());
        }
        #[cfg(feature = "ocr")]
        if self.source_image_draft_ids.len() > 20 {
            errors.insert(
                "sourceImageDraftIds".into(),
                "too_many_source_images".into(),
            );
        }
        if errors.is_empty() {
            Ok(())
        } else {
            Err(errors)
        }
    }
}

impl ConfirmedExhibitionInputDto {
    pub fn validate_and_normalize(&mut self) -> Result<(), BTreeMap<String, String>> {
        let mut errors = BTreeMap::new();
        self.name = self.name.trim().to_owned();
        if !(1..=500).contains(&self.name.chars().count()) {
            errors.insert("name".into(), "invalid_name_length".into());
        }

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

        if self.original_text.len() > 1_048_576 {
            errors.insert("originalText".into(), "original_text_too_large".into());
        }
        if self.time_zone.parse::<Tz>().is_err() {
            errors.insert("timeZone".into(), "invalid_time_zone".into());
        }
        if self.source_url.as_ref().is_some_and(|value| {
            value.chars().count() > 2_048
                || Url::parse(value)
                    .map(|url| !matches!(url.scheme(), "http" | "https"))
                    .unwrap_or(true)
        }) {
            errors.insert("sourceUrl".into(), "invalid_source_url".into());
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

fn parse_canonical_date(value: &str) -> Option<NaiveDate> {
    NaiveDate::parse_from_str(value, "%Y-%m-%d")
        .ok()
        .filter(|parsed| parsed.format("%Y-%m-%d").to_string() == value)
}

fn validate_dates(value: &ConfirmedExhibitionInputDto, errors: &mut BTreeMap<String, String>) {
    match value.date_kind {
        DateKind::Unknown => {
            if value.start_date.is_some() || value.end_date_inclusive.is_some() {
                errors.insert("startDate".into(), "dates_must_be_empty".into());
            }
        }
        DateKind::SingleDay | DateKind::Range => {
            let Some(start) = value.start_date.as_deref().and_then(parse_canonical_date) else {
                errors.insert("startDate".into(), "invalid_date".into());
                return;
            };
            let Some(end) = value
                .end_date_inclusive
                .as_deref()
                .and_then(parse_canonical_date)
            else {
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
