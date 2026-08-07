pub mod types;

use crate::artifact::manifest::BackupKind;
use crate::db::exhibition_repository::{
    ArchiveFilter, ExhibitionCursor, ExhibitionDto, ExhibitionListQuery, NewExhibitionRecord,
    get_exhibition, list_exhibitions,
};
use crate::domain::exhibition::CreatedVia;
use crate::durable_fs::{DurableFs, PlatformDurableFs};
use crate::services::backup;
use crate::state::RuntimeServices;
use crate::transfer::types::{JsonExportV1, TransferExhibitionV1};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, HashMap};
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::Path;
use std::sync::Mutex;
use std::time::{SystemTime, UNIX_EPOCH};
use uuid::Uuid;

const MAX_TRANSFER_BYTES: usize = 100 * 1024 * 1024;
const MAX_TRANSFER_RECORDS: usize = 100_000;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ImportKind {
    Json,
    Csv,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ConflictAction {
    Skip,
    ImportAsCopy,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ExportResultDto {
    pub file_name: String,
    pub byte_count: u64,
    pub record_count: u32,
    pub sha256: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ImportPreviewRowDto {
    pub id: Uuid,
    pub name: String,
    pub disposition: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ImportSessionSummaryDto {
    pub session_id: Uuid,
    pub file_name: String,
    pub total_count: u32,
    pub new_count: u32,
    pub duplicate_count: u32,
    pub conflict_count: u32,
    pub rows: Vec<ImportPreviewRowDto>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ImportCommitResultDto {
    pub imported_count: u32,
    pub skipped_count: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TransferError {
    InvalidFile,
    TooLarge,
    TargetExists,
    SessionMissing,
    PreviewStale,
    BackupFailed,
    Persistence,
}

#[derive(Debug, Clone)]
struct ImportSession {
    kind: ImportKind,
    records: Vec<TransferExhibitionV1>,
    target_revisions: HashMap<Uuid, Option<u32>>,
}

#[derive(Default)]
pub struct ImportSessionRegistry {
    sessions: Mutex<HashMap<Uuid, ImportSession>>,
}

pub async fn export_json(
    services: &RuntimeServices,
    destination: &Path,
) -> Result<ExportResultDto, TransferError> {
    let records = all_exhibitions(&services.database).await?;
    let settings = crate::db::settings_repository::get_app_settings(&services.database)
        .await
        .map_err(|_| TransferError::Persistence)?;
    let mut exported_settings = BTreeMap::new();
    exported_settings.insert(
        "default_time_zone".into(),
        serde_json::json!(settings.default_time_zone),
    );
    exported_settings.insert(
        "deepseek_model".into(),
        serde_json::json!(settings.deepseek_model),
    );
    exported_settings.insert(
        "backup_policy".into(),
        serde_json::to_value(settings.backup_policy).map_err(|_| TransferError::Persistence)?,
    );
    let document = JsonExportV1 {
        format_version: 1,
        exported_at_ms: now_ms()?,
        exhibitions: records.into_iter().map(Into::into).collect(),
        settings: exported_settings,
    };
    let bytes = serde_json::to_vec_pretty(&document).map_err(|_| TransferError::Persistence)?;
    publish_transfer(destination, &bytes, document.exhibitions.len())
}

pub async fn export_csv(
    services: &RuntimeServices,
    destination: &Path,
) -> Result<ExportResultDto, TransferError> {
    let records = all_exhibitions(&services.database)
        .await?
        .into_iter()
        .map(Into::into)
        .collect::<Vec<_>>();
    let bytes = export_csv_bytes(&records)?;
    publish_transfer(destination, &bytes, records.len())
}

pub async fn preview_import(
    services: &RuntimeServices,
    registry: &ImportSessionRegistry,
    kind: ImportKind,
    source: &Path,
) -> Result<ImportSessionSummaryDto, TransferError> {
    let metadata = fs::metadata(source).map_err(|_| TransferError::InvalidFile)?;
    if metadata.len() > MAX_TRANSFER_BYTES as u64 {
        return Err(TransferError::TooLarge);
    }
    let bytes = fs::read(source).map_err(|_| TransferError::InvalidFile)?;
    let records = match kind {
        ImportKind::Json => parse_json(&bytes)?,
        ImportKind::Csv => parse_csv(&bytes)?,
    };
    if records.len() > MAX_TRANSFER_RECORDS {
        return Err(TransferError::TooLarge);
    }
    for record in &records {
        let mut input = record.input();
        input
            .validate_and_normalize()
            .map_err(|_| TransferError::InvalidFile)?;
    }
    let current = all_exhibitions(&services.database).await?;
    let current_map = current
        .into_iter()
        .map(|item| (item.id, item))
        .collect::<HashMap<_, _>>();
    let mut target_revisions = HashMap::new();
    let mut rows = Vec::with_capacity(records.len());
    let mut new_count = 0;
    let mut duplicate_count = 0;
    let mut conflict_count = 0;
    for record in &records {
        let disposition = match current_map.get(&record.id) {
            None => {
                new_count += 1;
                target_revisions.insert(record.id, None);
                "new"
            }
            Some(existing) if TransferExhibitionV1::from(existing.clone()) == *record => {
                duplicate_count += 1;
                target_revisions.insert(record.id, Some(existing.revision));
                "duplicate"
            }
            Some(existing) => {
                conflict_count += 1;
                target_revisions.insert(record.id, Some(existing.revision));
                "conflict"
            }
        };
        rows.push(ImportPreviewRowDto {
            id: record.id,
            name: record.name.clone(),
            disposition: disposition.into(),
        });
    }
    let session_id = Uuid::now_v7();
    let file_name = source
        .file_name()
        .and_then(|value| value.to_str())
        .unwrap_or("import")
        .to_owned();
    registry
        .sessions
        .lock()
        .map_err(|_| TransferError::Persistence)?
        .insert(
            session_id,
            ImportSession {
                kind,
                records,
                target_revisions,
            },
        );
    Ok(ImportSessionSummaryDto {
        session_id,
        file_name,
        total_count: rows.len() as u32,
        new_count,
        duplicate_count,
        conflict_count,
        rows,
    })
}

pub async fn commit_import(
    services: &RuntimeServices,
    registry: &ImportSessionRegistry,
    session_id: Uuid,
    conflict_action: ConflictAction,
) -> Result<ImportCommitResultDto, TransferError> {
    let session = registry
        .sessions
        .lock()
        .map_err(|_| TransferError::Persistence)?
        .get(&session_id)
        .cloned()
        .ok_or(TransferError::SessionMissing)?;
    let permit = services.write_gate.acquire().await;
    services
        .write_gate
        .verify(&permit)
        .map_err(|_| TransferError::Persistence)?;
    for (id, expected) in &session.target_revisions {
        let actual = get_exhibition(&services.database, *id)
            .await
            .ok()
            .map(|item| item.revision);
        if actual != *expected {
            return Err(TransferError::PreviewStale);
        }
    }
    backup::create_backup_with_permit(services, &permit, BackupKind::PreImport)
        .await
        .map_err(|_| TransferError::BackupFailed)?;
    let now = now_ms()?;
    let mut inserts = Vec::new();
    let mut skipped = 0_u32;
    for record in session.records {
        match session.target_revisions.get(&record.id).copied().flatten() {
            None => {
                let id = record.id;
                inserts.push(import_record(record, id, session.kind, false, now));
            }
            Some(_) if conflict_action == ConflictAction::ImportAsCopy => {
                inserts.push(import_record(
                    record,
                    Uuid::now_v7(),
                    session.kind,
                    true,
                    now,
                ));
            }
            Some(_) => skipped += 1,
        }
    }
    crate::db::transfer_repository::insert_import_records(&services.database, inserts.clone())
        .await
        .map_err(|_| TransferError::Persistence)?;
    registry
        .sessions
        .lock()
        .map_err(|_| TransferError::Persistence)?
        .remove(&session_id);
    Ok(ImportCommitResultDto {
        imported_count: inserts.len() as u32,
        skipped_count: skipped,
    })
}

pub fn cancel_import(
    registry: &ImportSessionRegistry,
    session_id: Uuid,
) -> Result<(), TransferError> {
    registry
        .sessions
        .lock()
        .map_err(|_| TransferError::Persistence)?
        .remove(&session_id)
        .ok_or(TransferError::SessionMissing)?;
    Ok(())
}

fn import_record(
    record: TransferExhibitionV1,
    id: Uuid,
    kind: ImportKind,
    copy: bool,
    now: i64,
) -> NewExhibitionRecord {
    let created_via = if copy {
        match kind {
            ImportKind::Json => CreatedVia::JsonImport,
            ImportKind::Csv => CreatedVia::CsvImport,
        }
    } else {
        match kind {
            ImportKind::Json => record.created_via,
            ImportKind::Csv => CreatedVia::CsvImport,
        }
    };
    NewExhibitionRecord {
        id,
        exhibition: record.input(),
        created_via,
        lifecycle_status: record.lifecycle_status,
        archived_at_ms: record.archived_at_ms,
        extraction_model: record.extraction_model,
        extraction_schema_version: record.extraction_schema_version,
        confirmed_at_ms: if copy { now } else { record.confirmed_at_ms },
        revision: if copy { 1 } else { record.revision },
        created_at_ms: if copy { now } else { record.created_at_ms },
        updated_at_ms: if copy { now } else { record.updated_at_ms },
    }
}

async fn all_exhibitions(
    database: &crate::db::Database,
) -> Result<Vec<ExhibitionDto>, TransferError> {
    let mut result = Vec::new();
    let mut cursor: Option<ExhibitionCursor> = None;
    loop {
        let page = list_exhibitions(
            database,
            ExhibitionListQuery {
                search: None,
                archive_filter: ArchiveFilter::All,
                lifecycle_status: None,
                date_kind: None,
                limit: 100,
                cursor,
            },
        )
        .await
        .map_err(|_| TransferError::Persistence)?;
        result.extend(page.items);
        cursor = page.next_cursor;
        if cursor.is_none() {
            break;
        }
    }
    Ok(result)
}

fn parse_json(bytes: &[u8]) -> Result<Vec<TransferExhibitionV1>, TransferError> {
    let document: JsonExportV1 =
        serde_json::from_slice(bytes).map_err(|_| TransferError::InvalidFile)?;
    if document.format_version != 1 || document.exhibitions.len() > MAX_TRANSFER_RECORDS {
        return Err(TransferError::InvalidFile);
    }
    Ok(document.exhibitions)
}

fn publish_transfer(
    destination: &Path,
    bytes: &[u8],
    records: usize,
) -> Result<ExportResultDto, TransferError> {
    if bytes.len() > MAX_TRANSFER_BYTES {
        return Err(TransferError::TooLarge);
    }
    if destination.exists() {
        return Err(TransferError::TargetExists);
    }
    let parent = destination.parent().ok_or(TransferError::Persistence)?;
    let temp = parent.join(format!(".transfer-{}.tmp", Uuid::now_v7()));
    let mut file = OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&temp)
        .map_err(|_| TransferError::Persistence)?;
    file.write_all(bytes)
        .map_err(|_| TransferError::Persistence)?;
    PlatformDurableFs
        .flush_file(&file)
        .map_err(|_| TransferError::Persistence)?;
    drop(file);
    if fs::read(&temp).map_err(|_| TransferError::Persistence)? != bytes {
        let _ = fs::remove_file(&temp);
        return Err(TransferError::Persistence);
    }
    PlatformDurableFs
        .publish_new(&temp, destination)
        .map_err(|_| TransferError::Persistence)?;
    Ok(ExportResultDto {
        file_name: destination
            .file_name()
            .and_then(|value| value.to_str())
            .unwrap_or("export")
            .into(),
        byte_count: bytes.len() as u64,
        record_count: records as u32,
        sha256: format!("{:x}", Sha256::digest(bytes)),
    })
}

fn now_ms() -> Result<i64, TransferError> {
    Ok(SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_err(|_| TransferError::Persistence)?
        .as_millis() as i64)
}

fn parse_csv(bytes: &[u8]) -> Result<Vec<TransferExhibitionV1>, TransferError> {
    csv_codec::decode(bytes)
}

pub fn export_csv_bytes(records: &[TransferExhibitionV1]) -> Result<Vec<u8>, TransferError> {
    csv_codec::encode(records)
}

mod csv_codec;
