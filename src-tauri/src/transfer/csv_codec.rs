use super::{TransferError, TransferExhibitionV1};
use crate::domain::exhibition::{CreatedVia, DateKind, LifecycleStatus};
use std::collections::HashSet;
use uuid::Uuid;

const HEADERS: [&str; 25] = [
    "__format_version",
    "id",
    "name",
    "date_kind",
    "start_date",
    "end_date_inclusive",
    "time_zone",
    "venue_name",
    "address",
    "opening_hours_text",
    "ticket_price_text",
    "original_text",
    "source_url",
    "notes",
    "created_via",
    "lifecycle_status",
    "archived_at_ms",
    "extraction_model",
    "extraction_schema_version",
    "confirmed_at_ms",
    "revision",
    "created_at_ms",
    "updated_at_ms",
    "__null_fields",
    "__formula_escaped_fields",
];

const NULLABLE: [&str; 11] = [
    "start_date",
    "end_date_inclusive",
    "venue_name",
    "address",
    "opening_hours_text",
    "ticket_price_text",
    "source_url",
    "notes",
    "archived_at_ms",
    "extraction_model",
    "extraction_schema_version",
];

const STRING_FIELDS: [&str; 14] = [
    "id",
    "name",
    "date_kind",
    "start_date",
    "end_date_inclusive",
    "time_zone",
    "venue_name",
    "address",
    "opening_hours_text",
    "ticket_price_text",
    "original_text",
    "source_url",
    "notes",
    "created_via",
];

pub fn encode(records: &[TransferExhibitionV1]) -> Result<Vec<u8>, TransferError> {
    let mut bytes = vec![0xef, 0xbb, 0xbf];
    {
        let mut writer = csv::WriterBuilder::new().from_writer(&mut bytes);
        writer
            .write_record(HEADERS)
            .map_err(|_| TransferError::Persistence)?;
        for item in records {
            let mut nulls = Vec::new();
            let mut values = vec![
                "1".into(),
                item.id.to_string(),
                item.name.clone(),
                date_kind(item.date_kind).into(),
                optional(&item.start_date, "start_date", &mut nulls),
                optional(&item.end_date_inclusive, "end_date_inclusive", &mut nulls),
                item.time_zone.clone(),
                optional(&item.venue_name, "venue_name", &mut nulls),
                optional(&item.address, "address", &mut nulls),
                optional(&item.opening_hours_text, "opening_hours_text", &mut nulls),
                optional(&item.ticket_price_text, "ticket_price_text", &mut nulls),
                item.original_text.clone(),
                optional(&item.source_url, "source_url", &mut nulls),
                optional(&item.notes, "notes", &mut nulls),
                created_via(item.created_via).into(),
                lifecycle(item.lifecycle_status).into(),
                optional_number(item.archived_at_ms, "archived_at_ms", &mut nulls),
                optional(&item.extraction_model, "extraction_model", &mut nulls),
                optional_number(
                    item.extraction_schema_version,
                    "extraction_schema_version",
                    &mut nulls,
                ),
                item.confirmed_at_ms.to_string(),
                item.revision.to_string(),
                item.created_at_ms.to_string(),
                item.updated_at_ms.to_string(),
                String::new(),
                String::new(),
            ];
            let mut escaped = Vec::new();
            for field in STRING_FIELDS {
                let index = HEADERS
                    .iter()
                    .position(|header| *header == field)
                    .expect("fixed header");
                if dangerous(&values[index]) {
                    values[index].insert(0, '\'');
                    escaped.push(field);
                }
            }
            nulls.sort_unstable();
            escaped.sort_unstable();
            values[23] = serde_json::to_string(&nulls).map_err(|_| TransferError::Persistence)?;
            values[24] = serde_json::to_string(&escaped).map_err(|_| TransferError::Persistence)?;
            writer
                .write_record(values)
                .map_err(|_| TransferError::Persistence)?;
        }
        writer.flush().map_err(|_| TransferError::Persistence)?;
    }
    Ok(bytes)
}

pub fn decode(bytes: &[u8]) -> Result<Vec<TransferExhibitionV1>, TransferError> {
    let bytes = bytes.strip_prefix(&[0xef, 0xbb, 0xbf]).unwrap_or(bytes);
    let mut reader = csv::ReaderBuilder::new().from_reader(bytes);
    if reader
        .headers()
        .map_err(|_| TransferError::InvalidFile)?
        .iter()
        .ne(HEADERS)
    {
        return Err(TransferError::InvalidFile);
    }
    reader
        .records()
        .map(|row| decode_row(&row.map_err(|_| TransferError::InvalidFile)?))
        .collect()
}

fn decode_row(row: &csv::StringRecord) -> Result<TransferExhibitionV1, TransferError> {
    if row.len() != HEADERS.len() || &row[0] != "1" {
        return Err(TransferError::InvalidFile);
    }
    let nulls = strict_list(&row[23], &NULLABLE)?;
    let escaped = strict_list(&row[24], &STRING_FIELDS)?;
    let value = |name: &str| -> Result<String, TransferError> {
        let index = HEADERS
            .iter()
            .position(|header| *header == name)
            .ok_or(TransferError::InvalidFile)?;
        let raw = row.get(index).ok_or(TransferError::InvalidFile)?;
        if escaped.contains(name) {
            raw.strip_prefix('\'')
                .map(str::to_owned)
                .ok_or(TransferError::InvalidFile)
        } else {
            Ok(raw.to_owned())
        }
    };
    let optional = |name: &str, value: String| -> Result<Option<String>, TransferError> {
        if nulls.contains(name) {
            if !value.is_empty() {
                return Err(TransferError::InvalidFile);
            }
            Ok(None)
        } else {
            Ok(Some(value))
        }
    };
    Ok(TransferExhibitionV1 {
        id: Uuid::parse_str(&value("id")?).map_err(|_| TransferError::InvalidFile)?,
        name: value("name")?,
        date_kind: parse_date_kind(&value("date_kind")?)?,
        start_date: optional("start_date", value("start_date")?)?,
        end_date_inclusive: optional("end_date_inclusive", value("end_date_inclusive")?)?,
        time_zone: value("time_zone")?,
        venue_name: optional("venue_name", value("venue_name")?)?,
        address: optional("address", value("address")?)?,
        opening_hours_text: optional("opening_hours_text", value("opening_hours_text")?)?,
        ticket_price_text: optional("ticket_price_text", value("ticket_price_text")?)?,
        original_text: value("original_text")?,
        source_url: optional("source_url", value("source_url")?)?,
        notes: optional("notes", value("notes")?)?,
        created_via: parse_created_via(&value("created_via")?)?,
        lifecycle_status: parse_lifecycle(&value("lifecycle_status")?)?,
        archived_at_ms: optional_i64("archived_at_ms", &row[16], &nulls)?,
        extraction_model: optional("extraction_model", value("extraction_model")?)?,
        extraction_schema_version: optional_i64("extraction_schema_version", &row[18], &nulls)?,
        confirmed_at_ms: parse_i64(&row[19])?,
        revision: row[20].parse().map_err(|_| TransferError::InvalidFile)?,
        created_at_ms: parse_i64(&row[21])?,
        updated_at_ms: parse_i64(&row[22])?,
    })
}

fn strict_list<'a>(json: &str, allowed: &[&'a str]) -> Result<HashSet<&'a str>, TransferError> {
    let values: Vec<String> = serde_json::from_str(json).map_err(|_| TransferError::InvalidFile)?;
    let mut result = HashSet::new();
    for value in values {
        let item = allowed
            .iter()
            .copied()
            .find(|allowed| *allowed == value)
            .ok_or(TransferError::InvalidFile)?;
        if !result.insert(item) {
            return Err(TransferError::InvalidFile);
        }
    }
    Ok(result)
}

fn optional(value: &Option<String>, field: &'static str, nulls: &mut Vec<&'static str>) -> String {
    value.clone().unwrap_or_else(|| {
        nulls.push(field);
        String::new()
    })
}
fn optional_number(
    value: Option<i64>,
    field: &'static str,
    nulls: &mut Vec<&'static str>,
) -> String {
    value.map(|value| value.to_string()).unwrap_or_else(|| {
        nulls.push(field);
        String::new()
    })
}
fn optional_i64(
    field: &str,
    value: &str,
    nulls: &HashSet<&str>,
) -> Result<Option<i64>, TransferError> {
    if nulls.contains(field) {
        if value.is_empty() {
            Ok(None)
        } else {
            Err(TransferError::InvalidFile)
        }
    } else {
        Ok(Some(parse_i64(value)?))
    }
}
fn parse_i64(value: &str) -> Result<i64, TransferError> {
    value.parse().map_err(|_| TransferError::InvalidFile)
}
fn dangerous(value: &str) -> bool {
    value
        .chars()
        .find(|character| !character.is_whitespace() && !character.is_control())
        .is_some_and(|character| matches!(character, '=' | '+' | '-' | '@'))
}
fn date_kind(value: DateKind) -> &'static str {
    match value {
        DateKind::Unknown => "unknown",
        DateKind::SingleDay => "single_day",
        DateKind::Range => "range",
    }
}
fn lifecycle(value: LifecycleStatus) -> &'static str {
    match value {
        LifecycleStatus::Active => "active",
        LifecycleStatus::Cancelled => "cancelled",
    }
}
fn created_via(value: CreatedVia) -> &'static str {
    match value {
        CreatedVia::Manual => "manual",
        CreatedVia::DeepseekConfirmed => "deepseek_confirmed",
        CreatedVia::JsonImport => "json_import",
        CreatedVia::CsvImport => "csv_import",
        CreatedVia::PackageImport => "package_import",
    }
}
fn parse_date_kind(value: &str) -> Result<DateKind, TransferError> {
    match value {
        "unknown" => Ok(DateKind::Unknown),
        "single_day" => Ok(DateKind::SingleDay),
        "range" => Ok(DateKind::Range),
        _ => Err(TransferError::InvalidFile),
    }
}
fn parse_lifecycle(value: &str) -> Result<LifecycleStatus, TransferError> {
    match value {
        "active" => Ok(LifecycleStatus::Active),
        "cancelled" => Ok(LifecycleStatus::Cancelled),
        _ => Err(TransferError::InvalidFile),
    }
}
fn parse_created_via(value: &str) -> Result<CreatedVia, TransferError> {
    match value {
        "manual" => Ok(CreatedVia::Manual),
        "deepseek_confirmed" => Ok(CreatedVia::DeepseekConfirmed),
        "json_import" => Ok(CreatedVia::JsonImport),
        "csv_import" => Ok(CreatedVia::CsvImport),
        "package_import" => Ok(CreatedVia::PackageImport),
        _ => Err(TransferError::InvalidFile),
    }
}
