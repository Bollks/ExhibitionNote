use crate::db::Database;
use crate::db::exhibition_repository::NewExhibitionRecord;
use crate::domain::exhibition::{CreatedVia, DateKind, LifecycleStatus};
use rusqlite::params;

pub async fn insert_import_records(
    database: &Database,
    records: Vec<NewExhibitionRecord>,
) -> Result<(), ()> {
    database.connection.call(move |connection| -> rusqlite::Result<()> {
        let transaction = connection.transaction()?;
        for record in records {
            transaction.execute(
                "INSERT INTO exhibitions (id, name, date_kind, start_date, end_date_inclusive, time_zone, venue_name, address, opening_hours_text, ticket_price_text, original_text, source_url, notes, created_via, lifecycle_status, archived_at_ms, extraction_model, extraction_schema_version, confirmed_at_ms, revision, created_at_ms, updated_at_ms) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16, ?17, ?18, ?19, ?20, ?21, ?22)",
                params![record.id.to_string(), record.exhibition.name, date_kind(record.exhibition.date_kind), record.exhibition.start_date, record.exhibition.end_date_inclusive, record.exhibition.time_zone, record.exhibition.venue_name, record.exhibition.address, record.exhibition.opening_hours_text, record.exhibition.ticket_price_text, record.exhibition.original_text, record.exhibition.source_url, record.exhibition.notes, created_via(record.created_via), lifecycle(record.lifecycle_status), record.archived_at_ms, record.extraction_model, record.extraction_schema_version, record.confirmed_at_ms, record.revision, record.created_at_ms, record.updated_at_ms],
            )?;
        }
        transaction.commit()
    }).await.map_err(|_| ())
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
