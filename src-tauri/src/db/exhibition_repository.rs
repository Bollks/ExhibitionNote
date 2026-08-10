use crate::db::Database;
#[cfg(feature = "ocr")]
use crate::domain::attachment::{ExhibitionAttachmentDto, NewAttachmentRecord, StoredAttachment};
use crate::domain::exhibition::{
    ConfirmedExhibitionInputDto, CreatedVia, DateKind, LifecycleStatus,
};
use rusqlite::types::{Type, Value};
use rusqlite::{OptionalExtension, params, params_from_iter};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ArchiveFilter {
    Unarchived,
    Archived,
    All,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ExhibitionCursor {
    pub updated_at_ms: i64,
    pub id: Uuid,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ExhibitionListQuery {
    pub search: Option<String>,
    pub archive_filter: ArchiveFilter,
    pub lifecycle_status: Option<LifecycleStatus>,
    pub date_kind: Option<DateKind>,
    pub limit: u32,
    pub cursor: Option<ExhibitionCursor>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ExhibitionDto {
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

pub type ExhibitionSummaryDto = ExhibitionDto;

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ExhibitionPageDto {
    pub items: Vec<ExhibitionDto>,
    pub next_cursor: Option<ExhibitionCursor>,
}

#[derive(Debug, Clone)]
pub struct NewExhibitionRecord {
    pub id: Uuid,
    pub exhibition: ConfirmedExhibitionInputDto,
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

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ExhibitionRepositoryError {
    InvalidListLimit,
    NotFound,
    RevisionConflict,
    Persistence,
}

impl ExhibitionRepositoryError {
    pub const fn code(&self) -> &'static str {
        match self {
            Self::InvalidListLimit => "invalid_list_limit",
            Self::NotFound => "not_found",
            Self::RevisionConflict => "revision_conflict",
            Self::Persistence => "exhibition_persistence_failed",
        }
    }
}

pub async fn create_exhibition(
    database: &Database,
    record: NewExhibitionRecord,
) -> Result<ExhibitionDto, ExhibitionRepositoryError> {
    let created = dto_from_new(&record);
    database
        .connection
        .call(move |connection| -> rusqlite::Result<()> {
            connection.execute(
                "INSERT INTO exhibitions (id, name, date_kind, start_date, end_date_inclusive, time_zone, venue_name, address, opening_hours_text, ticket_price_text, original_text, source_url, notes, created_via, lifecycle_status, archived_at_ms, extraction_model, extraction_schema_version, confirmed_at_ms, revision, created_at_ms, updated_at_ms) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16, ?17, ?18, ?19, ?20, ?21, ?22)",
                params![
                    record.id.to_string(),
                    record.exhibition.name,
                    date_kind_text(record.exhibition.date_kind),
                    record.exhibition.start_date,
                    record.exhibition.end_date_inclusive,
                    record.exhibition.time_zone,
                    record.exhibition.venue_name,
                    record.exhibition.address,
                    record.exhibition.opening_hours_text,
                    record.exhibition.ticket_price_text,
                    record.exhibition.original_text,
                    record.exhibition.source_url,
                    record.exhibition.notes,
                    created_via_text(record.created_via),
                    lifecycle_text(record.lifecycle_status),
                    record.archived_at_ms,
                    record.extraction_model,
                    record.extraction_schema_version,
                    record.confirmed_at_ms,
                    record.revision,
                    record.created_at_ms,
                    record.updated_at_ms,
                ],
            )?;
            Ok(())
        })
        .await
        .map_err(|_| ExhibitionRepositoryError::Persistence)?;
    Ok(created)
}

#[cfg(feature = "ocr")]
pub async fn create_exhibition_with_attachments(
    database: &Database,
    record: NewExhibitionRecord,
    attachments: Vec<NewAttachmentRecord>,
) -> Result<ExhibitionDto, ExhibitionRepositoryError> {
    let created = dto_from_new(&record);
    database
        .connection
        .call(move |connection| -> rusqlite::Result<()> {
            let transaction = connection.transaction()?;
            transaction.execute(
                "INSERT INTO exhibitions (id, name, date_kind, start_date, end_date_inclusive, time_zone, venue_name, address, opening_hours_text, ticket_price_text, original_text, source_url, notes, created_via, lifecycle_status, archived_at_ms, extraction_model, extraction_schema_version, confirmed_at_ms, revision, created_at_ms, updated_at_ms) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16, ?17, ?18, ?19, ?20, ?21, ?22)",
                params![record.id.to_string(), record.exhibition.name, date_kind_text(record.exhibition.date_kind), record.exhibition.start_date, record.exhibition.end_date_inclusive, record.exhibition.time_zone, record.exhibition.venue_name, record.exhibition.address, record.exhibition.opening_hours_text, record.exhibition.ticket_price_text, record.exhibition.original_text, record.exhibition.source_url, record.exhibition.notes, created_via_text(record.created_via), lifecycle_text(record.lifecycle_status), record.archived_at_ms, record.extraction_model, record.extraction_schema_version, record.confirmed_at_ms, record.revision, record.created_at_ms, record.updated_at_ms],
            )?;
            for attachment in attachments {
                transaction.execute(
                    "INSERT INTO exhibition_attachments (id, exhibition_id, kind, relative_path, mime_type, width, height, file_size, sha256, created_at_ms) VALUES (?1, ?2, 'source_image', ?3, 'image/webp', ?4, ?5, ?6, ?7, ?8)",
                    params![attachment.id.to_string(), attachment.exhibition_id.to_string(), attachment.relative_path, attachment.width, attachment.height, attachment.file_size, attachment.sha256, attachment.created_at_ms],
                )?;
            }
            transaction.commit()
        })
        .await
        .map_err(|_| ExhibitionRepositoryError::Persistence)?;
    Ok(created)
}

#[cfg(feature = "ocr")]
pub async fn list_exhibition_attachments(
    database: &Database,
    exhibition_id: Uuid,
) -> Result<Vec<ExhibitionAttachmentDto>, ExhibitionRepositoryError> {
    let exhibition_id = exhibition_id.to_string();
    database.connection.call(move |connection| -> rusqlite::Result<Vec<ExhibitionAttachmentDto>> {
        let mut statement = connection.prepare("SELECT id, exhibition_id, mime_type, width, height, file_size, sha256 FROM exhibition_attachments WHERE exhibition_id=?1 ORDER BY created_at_ms, id")?;
        statement.query_map([exhibition_id], |row| Ok(ExhibitionAttachmentDto {
            id: parse_uuid(row.get(0)?, 0)?, exhibition_id: parse_uuid(row.get(1)?, 1)?, mime_type: row.get(2)?, width: row.get(3)?, height: row.get(4)?, file_size: row.get(5)?, sha256: row.get(6)?,
        }))?.collect()
    }).await.map_err(|_| ExhibitionRepositoryError::Persistence)
}

#[cfg(feature = "ocr")]
pub async fn get_attachment(
    database: &Database,
    attachment_id: Uuid,
) -> Result<StoredAttachment, ExhibitionRepositoryError> {
    let attachment_id = attachment_id.to_string();
    database.connection.call(move |connection| -> rusqlite::Result<Option<StoredAttachment>> {
        connection.query_row("SELECT id, exhibition_id, mime_type, width, height, file_size, sha256, relative_path FROM exhibition_attachments WHERE id=?1", [attachment_id], |row| Ok(StoredAttachment {
            dto: ExhibitionAttachmentDto { id: parse_uuid(row.get(0)?, 0)?, exhibition_id: parse_uuid(row.get(1)?, 1)?, mime_type: row.get(2)?, width: row.get(3)?, height: row.get(4)?, file_size: row.get(5)?, sha256: row.get(6)? },
            relative_path: row.get(7)?,
        })).optional()
    }).await.map_err(|_| ExhibitionRepositoryError::Persistence)?.ok_or(ExhibitionRepositoryError::NotFound)
}

#[cfg(feature = "ocr")]
pub async fn attachment_storage_stats(
    database: &Database,
) -> Result<(u64, u64), ExhibitionRepositoryError> {
    database
        .connection
        .call(|connection| -> rusqlite::Result<(u64, u64)> {
            connection.query_row(
                "SELECT COUNT(*), COALESCE(SUM(file_size), 0) FROM exhibition_attachments",
                [],
                |row| Ok((row.get(0)?, row.get(1)?)),
            )
        })
        .await
        .map_err(|_| ExhibitionRepositoryError::Persistence)
}

#[cfg(feature = "ocr")]
pub async fn all_attachment_relative_paths(
    database: &Database,
) -> Result<std::collections::HashSet<String>, ExhibitionRepositoryError> {
    database
        .connection
        .call(
            |connection| -> rusqlite::Result<std::collections::HashSet<String>> {
                let mut statement =
                    connection.prepare("SELECT relative_path FROM exhibition_attachments")?;
                statement.query_map([], |row| row.get(0))?.collect()
            },
        )
        .await
        .map_err(|_| ExhibitionRepositoryError::Persistence)
}

pub async fn get_exhibition(
    database: &Database,
    id: Uuid,
) -> Result<ExhibitionDto, ExhibitionRepositoryError> {
    let id = id.to_string();
    database
        .connection
        .call(
            move |connection| -> rusqlite::Result<Option<ExhibitionDto>> {
                connection
                    .query_row(
                        &format!("SELECT {EXHIBITION_COLUMNS} FROM exhibitions WHERE id = ?1"),
                        [id],
                        row_to_exhibition,
                    )
                    .optional()
            },
        )
        .await
        .map_err(|_| ExhibitionRepositoryError::Persistence)?
        .ok_or(ExhibitionRepositoryError::NotFound)
}

pub async fn list_exhibitions(
    database: &Database,
    mut query: ExhibitionListQuery,
) -> Result<ExhibitionPageDto, ExhibitionRepositoryError> {
    if !(1..=100).contains(&query.limit) {
        return Err(ExhibitionRepositoryError::InvalidListLimit);
    }
    query.search = query
        .search
        .map(|value| value.trim().to_owned())
        .filter(|value| !value.is_empty());
    database
        .connection
        .call(move |connection| -> rusqlite::Result<ExhibitionPageDto> {
            let mut clauses = Vec::new();
            let mut values = Vec::<Value>::new();
            match query.archive_filter {
                ArchiveFilter::Unarchived => clauses.push("archived_at_ms IS NULL"),
                ArchiveFilter::Archived => clauses.push("archived_at_ms IS NOT NULL"),
                ArchiveFilter::All => {}
            }
            if let Some(status) = query.lifecycle_status {
                clauses.push("lifecycle_status = ?");
                values.push(lifecycle_text(status).to_owned().into());
            }
            if let Some(kind) = query.date_kind {
                clauses.push("date_kind = ?");
                values.push(date_kind_text(kind).to_owned().into());
            }
            if let Some(search) = query.search {
                clauses.push("(name LIKE ? ESCAPE '\\' OR venue_name LIKE ? ESCAPE '\\' OR address LIKE ? ESCAPE '\\')");
                let pattern = format!("%{}%", escape_like(&search));
                values.extend([pattern.clone().into(), pattern.clone().into(), pattern.into()]);
            }
            if let Some(cursor) = query.cursor {
                clauses.push("(updated_at_ms < ? OR (updated_at_ms = ? AND id < ?))");
                values.extend([
                    cursor.updated_at_ms.into(),
                    cursor.updated_at_ms.into(),
                    cursor.id.to_string().into(),
                ]);
            }
            let where_clause = if clauses.is_empty() {
                String::new()
            } else {
                format!(" WHERE {}", clauses.join(" AND "))
            };
            values.push(i64::from(query.limit + 1).into());
            let sql = format!(
                "SELECT {EXHIBITION_COLUMNS} FROM exhibitions{where_clause} ORDER BY updated_at_ms DESC, id DESC LIMIT ?"
            );
            let mut statement = connection.prepare(&sql)?;
            let rows = statement.query_map(params_from_iter(values), row_to_exhibition)?;
            let mut items = rows.collect::<rusqlite::Result<Vec<_>>>()?;
            let has_more = items.len() > query.limit as usize;
            if has_more {
                items.pop();
            }
            let next_cursor = has_more && !items.is_empty();
            let next_cursor = next_cursor.then(|| {
                let last = items.last().expect("non-empty page");
                ExhibitionCursor {
                    updated_at_ms: last.updated_at_ms,
                    id: last.id,
                }
            });
            Ok(ExhibitionPageDto { items, next_cursor })
        })
        .await
        .map_err(|_| ExhibitionRepositoryError::Persistence)
}

pub async fn list_calendar_exhibitions(
    database: &Database,
    start_date: &str,
    end_date_exclusive: &str,
    include_archived: bool,
) -> Result<Vec<ExhibitionSummaryDto>, ExhibitionRepositoryError> {
    let start_date = start_date.to_owned();
    let end_date_exclusive = end_date_exclusive.to_owned();
    database
        .connection
        .call(move |connection| -> rusqlite::Result<Vec<ExhibitionSummaryDto>> {
            let archive = if include_archived {
                ""
            } else {
                " AND archived_at_ms IS NULL"
            };
            let sql = format!(
                "SELECT {EXHIBITION_COLUMNS} FROM exhibitions WHERE start_date < ?1 AND end_date_inclusive >= ?2{archive} ORDER BY start_date ASC, id ASC"
            );
            let mut statement = connection.prepare(&sql)?;
            statement
                .query_map(params![end_date_exclusive, start_date], row_to_exhibition)?
                .collect()
        })
        .await
        .map_err(|_| ExhibitionRepositoryError::Persistence)
}

pub async fn update_exhibition(
    database: &Database,
    id: Uuid,
    expected_revision: u32,
    exhibition: ConfirmedExhibitionInputDto,
    updated_at_ms: i64,
) -> Result<ExhibitionDto, ExhibitionRepositoryError> {
    let id_text = id.to_string();
    let outcome = database
        .connection
        .call(move |connection| -> rusqlite::Result<MutationOutcome> {
            let changed = connection.execute(
                "UPDATE exhibitions SET name=?1, date_kind=?2, start_date=?3, end_date_inclusive=?4, time_zone=?5, venue_name=?6, address=?7, opening_hours_text=?8, ticket_price_text=?9, original_text=?10, source_url=?11, notes=?12, revision=revision+1, updated_at_ms=?13 WHERE id=?14 AND revision=?15",
                params![exhibition.name, date_kind_text(exhibition.date_kind), exhibition.start_date, exhibition.end_date_inclusive, exhibition.time_zone, exhibition.venue_name, exhibition.address, exhibition.opening_hours_text, exhibition.ticket_price_text, exhibition.original_text, exhibition.source_url, exhibition.notes, updated_at_ms, id_text, expected_revision],
            )?;
            mutation_outcome(connection, &id_text, changed)
        })
        .await
        .map_err(|_| ExhibitionRepositoryError::Persistence)?;
    finish_mutation(database, id, outcome).await
}

pub async fn set_exhibition_lifecycle(
    database: &Database,
    id: Uuid,
    expected_revision: u32,
    lifecycle_status: LifecycleStatus,
    updated_at_ms: i64,
) -> Result<ExhibitionDto, ExhibitionRepositoryError> {
    mutate_simple(
        database,
        id,
        expected_revision,
        "lifecycle_status",
        lifecycle_text(lifecycle_status).to_owned().into(),
        updated_at_ms,
    )
    .await
}

pub async fn set_exhibition_archived(
    database: &Database,
    id: Uuid,
    expected_revision: u32,
    archived_at_ms: Option<i64>,
    updated_at_ms: i64,
) -> Result<ExhibitionDto, ExhibitionRepositoryError> {
    mutate_simple(
        database,
        id,
        expected_revision,
        "archived_at_ms",
        archived_at_ms.map_or(Value::Null, Value::Integer),
        updated_at_ms,
    )
    .await
}

pub async fn delete_exhibition(
    database: &Database,
    id: Uuid,
    expected_revision: u32,
) -> Result<Vec<String>, ExhibitionRepositoryError> {
    let id_text = id.to_string();
    let outcome = database
        .connection
        .call(move |connection| -> rusqlite::Result<(MutationOutcome, Vec<String>)> {
            let transaction = connection.transaction()?;
            let attachments = {
                let mut statement = transaction.prepare(
                    "SELECT relative_path FROM exhibition_attachments WHERE exhibition_id=?1 ORDER BY id",
                )?;
                statement
                    .query_map([&id_text], |row| row.get(0))?
                    .collect::<rusqlite::Result<Vec<String>>>()?
            };
            let changed = transaction.execute(
                "DELETE FROM exhibitions WHERE id=?1 AND revision=?2",
                params![id_text, expected_revision],
            )?;
            let outcome = mutation_outcome(&transaction, &id_text, changed)?;
            transaction.commit()?;
            Ok((outcome, attachments))
        })
        .await
        .map_err(|_| ExhibitionRepositoryError::Persistence)?;
    match outcome.0 {
        MutationOutcome::Changed => Ok(outcome.1),
        MutationOutcome::NotFound => Err(ExhibitionRepositoryError::NotFound),
        MutationOutcome::RevisionConflict => Err(ExhibitionRepositoryError::RevisionConflict),
    }
}

async fn mutate_simple(
    database: &Database,
    id: Uuid,
    expected_revision: u32,
    column: &'static str,
    value: Value,
    updated_at_ms: i64,
) -> Result<ExhibitionDto, ExhibitionRepositoryError> {
    let id_text = id.to_string();
    let outcome = database
        .connection
        .call(move |connection| -> rusqlite::Result<MutationOutcome> {
            let sql = format!(
                "UPDATE exhibitions SET {column}=?1, revision=revision+1, updated_at_ms=?2 WHERE id=?3 AND revision=?4"
            );
            let changed = connection.execute(
                &sql,
                params![value, updated_at_ms, id_text, expected_revision],
            )?;
            mutation_outcome(connection, &id_text, changed)
        })
        .await
        .map_err(|_| ExhibitionRepositoryError::Persistence)?;
    finish_mutation(database, id, outcome).await
}

async fn finish_mutation(
    database: &Database,
    id: Uuid,
    outcome: MutationOutcome,
) -> Result<ExhibitionDto, ExhibitionRepositoryError> {
    match outcome {
        MutationOutcome::Changed => get_exhibition(database, id).await,
        MutationOutcome::NotFound => Err(ExhibitionRepositoryError::NotFound),
        MutationOutcome::RevisionConflict => Err(ExhibitionRepositoryError::RevisionConflict),
    }
}

#[derive(Debug, Clone, Copy)]
enum MutationOutcome {
    Changed,
    NotFound,
    RevisionConflict,
}

fn mutation_outcome(
    connection: &rusqlite::Connection,
    id: &str,
    changed: usize,
) -> rusqlite::Result<MutationOutcome> {
    if changed == 1 {
        return Ok(MutationOutcome::Changed);
    }
    let exists = connection
        .query_row("SELECT 1 FROM exhibitions WHERE id=?1", [id], |_| Ok(()))
        .optional()?
        .is_some();
    Ok(if exists {
        MutationOutcome::RevisionConflict
    } else {
        MutationOutcome::NotFound
    })
}

const EXHIBITION_COLUMNS: &str = "id, name, date_kind, start_date, end_date_inclusive, time_zone, venue_name, address, opening_hours_text, ticket_price_text, original_text, source_url, notes, created_via, lifecycle_status, archived_at_ms, extraction_model, extraction_schema_version, confirmed_at_ms, revision, created_at_ms, updated_at_ms";

fn row_to_exhibition(row: &rusqlite::Row<'_>) -> rusqlite::Result<ExhibitionDto> {
    Ok(ExhibitionDto {
        id: parse_uuid(row.get::<_, String>(0)?, 0)?,
        name: row.get(1)?,
        date_kind: parse_date_kind(&row.get::<_, String>(2)?, 2)?,
        start_date: row.get(3)?,
        end_date_inclusive: row.get(4)?,
        time_zone: row.get(5)?,
        venue_name: row.get(6)?,
        address: row.get(7)?,
        opening_hours_text: row.get(8)?,
        ticket_price_text: row.get(9)?,
        original_text: row.get(10)?,
        source_url: row.get(11)?,
        notes: row.get(12)?,
        created_via: parse_created_via(&row.get::<_, String>(13)?, 13)?,
        lifecycle_status: parse_lifecycle(&row.get::<_, String>(14)?, 14)?,
        archived_at_ms: row.get(15)?,
        extraction_model: row.get(16)?,
        extraction_schema_version: row.get(17)?,
        confirmed_at_ms: row.get(18)?,
        revision: row.get(19)?,
        created_at_ms: row.get(20)?,
        updated_at_ms: row.get(21)?,
    })
}

fn dto_from_new(record: &NewExhibitionRecord) -> ExhibitionDto {
    ExhibitionDto {
        id: record.id,
        name: record.exhibition.name.clone(),
        date_kind: record.exhibition.date_kind,
        start_date: record.exhibition.start_date.clone(),
        end_date_inclusive: record.exhibition.end_date_inclusive.clone(),
        time_zone: record.exhibition.time_zone.clone(),
        venue_name: record.exhibition.venue_name.clone(),
        address: record.exhibition.address.clone(),
        opening_hours_text: record.exhibition.opening_hours_text.clone(),
        ticket_price_text: record.exhibition.ticket_price_text.clone(),
        original_text: record.exhibition.original_text.clone(),
        source_url: record.exhibition.source_url.clone(),
        notes: record.exhibition.notes.clone(),
        created_via: record.created_via,
        lifecycle_status: record.lifecycle_status,
        archived_at_ms: record.archived_at_ms,
        extraction_model: record.extraction_model.clone(),
        extraction_schema_version: record.extraction_schema_version,
        confirmed_at_ms: record.confirmed_at_ms,
        revision: record.revision,
        created_at_ms: record.created_at_ms,
        updated_at_ms: record.updated_at_ms,
    }
}

fn date_kind_text(value: DateKind) -> &'static str {
    match value {
        DateKind::Unknown => "unknown",
        DateKind::SingleDay => "single_day",
        DateKind::Range => "range",
    }
}

fn lifecycle_text(value: LifecycleStatus) -> &'static str {
    match value {
        LifecycleStatus::Active => "active",
        LifecycleStatus::Cancelled => "cancelled",
    }
}

fn created_via_text(value: CreatedVia) -> &'static str {
    match value {
        CreatedVia::Manual => "manual",
        CreatedVia::DeepseekConfirmed => "deepseek_confirmed",
        CreatedVia::JsonImport => "json_import",
        CreatedVia::CsvImport => "csv_import",
        CreatedVia::PackageImport => "package_import",
    }
}

fn parse_uuid(value: String, column: usize) -> rusqlite::Result<Uuid> {
    Uuid::parse_str(&value).map_err(|error| {
        rusqlite::Error::FromSqlConversionFailure(column, Type::Text, Box::new(error))
    })
}

fn invalid_enum(column: usize) -> rusqlite::Error {
    rusqlite::Error::FromSqlConversionFailure(
        column,
        Type::Text,
        Box::new(std::io::Error::new(
            std::io::ErrorKind::InvalidData,
            "invalid Exhibition enum",
        )),
    )
}

fn parse_date_kind(value: &str, column: usize) -> rusqlite::Result<DateKind> {
    match value {
        "unknown" => Ok(DateKind::Unknown),
        "single_day" => Ok(DateKind::SingleDay),
        "range" => Ok(DateKind::Range),
        _ => Err(invalid_enum(column)),
    }
}

fn parse_lifecycle(value: &str, column: usize) -> rusqlite::Result<LifecycleStatus> {
    match value {
        "active" => Ok(LifecycleStatus::Active),
        "cancelled" => Ok(LifecycleStatus::Cancelled),
        _ => Err(invalid_enum(column)),
    }
}

fn parse_created_via(value: &str, column: usize) -> rusqlite::Result<CreatedVia> {
    match value {
        "manual" => Ok(CreatedVia::Manual),
        "deepseek_confirmed" => Ok(CreatedVia::DeepseekConfirmed),
        "json_import" => Ok(CreatedVia::JsonImport),
        "csv_import" => Ok(CreatedVia::CsvImport),
        "package_import" => Ok(CreatedVia::PackageImport),
        _ => Err(invalid_enum(column)),
    }
}

fn escape_like(value: &str) -> String {
    value
        .replace('\\', "\\\\")
        .replace('%', "\\%")
        .replace('_', "\\_")
}
