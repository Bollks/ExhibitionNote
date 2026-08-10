use crate::db::exhibition_repository::ExhibitionDto;
use crate::domain::exhibition::{
    ConfirmedExhibitionInputDto, CreatedVia, DateKind, LifecycleStatus,
};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use uuid::Uuid;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub struct TransferExhibitionV1 {
    pub id: Uuid,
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
    pub created_via: CreatedVia,
    pub lifecycle_status: LifecycleStatus,
    pub archived_at_ms: Option<i64>,
    pub extraction_model: Option<String>,
    pub extraction_schema_version: Option<i64>,
    pub confirmed_at_ms: i64,
    pub revision: u32,
    pub created_at_ms: i64,
    pub updated_at_ms: i64,
}

impl From<ExhibitionDto> for TransferExhibitionV1 {
    fn from(value: ExhibitionDto) -> Self {
        Self {
            id: value.id,
            name: value.name,
            date_kind: value.date_kind,
            start_date: value.start_date,
            end_date_inclusive: value.end_date_inclusive,
            time_zone: value.time_zone,
            venue_name: value.venue_name,
            address: value.address,
            opening_hours_text: value.opening_hours_text,
            ticket_price_text: value.ticket_price_text,
            original_text: value.original_text,
            source_url: value.source_url,
            notes: value.notes,
            created_via: value.created_via,
            lifecycle_status: value.lifecycle_status,
            archived_at_ms: value.archived_at_ms,
            extraction_model: value.extraction_model,
            extraction_schema_version: value.extraction_schema_version,
            confirmed_at_ms: value.confirmed_at_ms,
            revision: value.revision,
            created_at_ms: value.created_at_ms,
            updated_at_ms: value.updated_at_ms,
        }
    }
}

impl TransferExhibitionV1 {
    pub fn input(&self) -> ConfirmedExhibitionInputDto {
        ConfirmedExhibitionInputDto {
            name: self.name.clone(),
            date_kind: self.date_kind,
            start_date: self.start_date.clone(),
            end_date_inclusive: self.end_date_inclusive.clone(),
            time_zone: self.time_zone.clone(),
            venue_name: self.venue_name.clone(),
            address: self.address.clone(),
            opening_hours_text: self.opening_hours_text.clone(),
            ticket_price_text: self.ticket_price_text.clone(),
            original_text: self.original_text.clone(),
            source_url: self.source_url.clone(),
            notes: self.notes.clone(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub struct JsonExportV1 {
    pub format_version: u32,
    pub exported_at_ms: i64,
    pub exhibitions: Vec<TransferExhibitionV1>,
    pub settings: BTreeMap<String, serde_json::Value>,
}
