use crate::clock::{Clock, IdGenerator};
use crate::db::Database;
use crate::db::exhibition_repository::{
    ExhibitionDto, ExhibitionListQuery, ExhibitionPageDto, ExhibitionRepositoryError,
    NewExhibitionRecord, create_exhibition, delete_exhibition as delete_record,
    get_exhibition as get_record, list_calendar_exhibitions as list_calendar_records,
    list_exhibitions as list_records, set_exhibition_archived as archive_record,
    set_exhibition_lifecycle as lifecycle_record, update_exhibition as update_record,
};
use crate::domain::exhibition::{
    ConfirmedExhibitionInputDto, CreateConfirmedExhibitionRequestDto, CreatedVia,
    CreationProvenanceDto, LifecycleStatus,
};
use crate::services::deepseek::receipt_registry::DeepSeekReceiptRegistry;
use crate::write_gate::DataWriteGate;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Instant;
use uuid::Uuid;

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct UpdateExhibitionRequestDto {
    pub id: Uuid,
    pub expected_revision: u32,
    pub exhibition: ConfirmedExhibitionInputDto,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SetExhibitionLifecycleRequestDto {
    pub id: Uuid,
    pub expected_revision: u32,
    pub lifecycle_status: LifecycleStatus,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SetExhibitionArchivedRequestDto {
    pub id: Uuid,
    pub expected_revision: u32,
    pub archived: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct DeleteExhibitionRequestDto {
    pub id: Uuid,
    pub expected_revision: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DeleteExhibitionResultDto {
    pub cleanup_warning_count: u32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ExhibitionServiceError {
    Validation(BTreeMap<String, String>),
    FeatureNotReady,
    InvalidExtractionReceipt,
    OcrNotEnabled,
    NotFound,
    RevisionConflict,
    Persistence,
}

impl ExhibitionServiceError {
    pub const fn code(&self) -> &'static str {
        match self {
            Self::Validation(_) => "validation_failed",
            Self::FeatureNotReady => "feature_not_ready",
            Self::InvalidExtractionReceipt => "invalid_extraction_receipt",
            Self::OcrNotEnabled => "ocr_not_enabled",
            Self::NotFound => "not_found",
            Self::RevisionConflict => "revision_conflict",
            Self::Persistence => "exhibition_persistence_failed",
        }
    }
}

pub async fn create_confirmed_exhibition(
    database: &Database,
    write_gate: &Arc<DataWriteGate>,
    mut request: CreateConfirmedExhibitionRequestDto,
    receipt_registry: Option<&Arc<DeepSeekReceiptRegistry>>,
    clock: &dyn Clock,
    ids: &dyn IdGenerator,
) -> Result<ExhibitionDto, ExhibitionServiceError> {
    if !request.source_image_draft_ids.is_empty() {
        return Err(ExhibitionServiceError::OcrNotEnabled);
    }
    request
        .validate_and_normalize()
        .map_err(ExhibitionServiceError::Validation)?;
    let now = clock
        .now_ms()
        .map_err(|_| ExhibitionServiceError::Persistence)?;
    let permit = write_gate.acquire().await;
    write_gate
        .verify(&permit)
        .map_err(|_| ExhibitionServiceError::Persistence)?;
    let operation_id = ids.next_id();
    let (created_via, extraction_model, extraction_schema_version, lease) = match request.provenance
    {
        CreationProvenanceDto::Manual => (CreatedVia::Manual, None, None, None),
        CreationProvenanceDto::DeepSeek { receipt_id } => {
            let registry = receipt_registry.ok_or(ExhibitionServiceError::FeatureNotReady)?;
            let source_hash: [u8; 32] =
                Sha256::digest(request.exhibition.original_text.as_bytes()).into();
            let lease = registry
                .reserve(receipt_id, operation_id, source_hash, Instant::now())
                .map_err(|_| ExhibitionServiceError::InvalidExtractionReceipt)?;
            (
                CreatedVia::DeepseekConfirmed,
                Some(lease.trusted_model().to_owned()),
                Some(i64::from(lease.trusted_schema_version())),
                Some(lease),
            )
        }
    };
    let record = NewExhibitionRecord {
        id: operation_id,
        exhibition: request.exhibition,
        created_via,
        lifecycle_status: LifecycleStatus::Active,
        archived_at_ms: None,
        extraction_model,
        extraction_schema_version,
        confirmed_at_ms: now,
        revision: 1,
        created_at_ms: now,
        updated_at_ms: now,
    };
    let created = create_exhibition(database, record)
        .await
        .map_err(map_repository)?;
    if let Some(lease) = lease {
        lease.consume_after_commit();
    }
    Ok(created)
}

#[cfg(feature = "ocr")]
#[allow(clippy::too_many_arguments)]
pub async fn create_confirmed_exhibition_with_images(
    database: &Database,
    write_gate: &Arc<DataWriteGate>,
    image_drafts: &Arc<crate::services::image_drafts::ImageDraftRegistry>,
    attachments_root: &Path,
    mut request: CreateConfirmedExhibitionRequestDto,
    receipt_registry: Option<&Arc<DeepSeekReceiptRegistry>>,
    clock: &dyn Clock,
    ids: &dyn IdGenerator,
) -> Result<ExhibitionDto, ExhibitionServiceError> {
    request
        .validate_and_normalize()
        .map_err(ExhibitionServiceError::Validation)?;
    let now = clock
        .now_ms()
        .map_err(|_| ExhibitionServiceError::Persistence)?;
    let permit = write_gate.acquire().await;
    write_gate
        .verify(&permit)
        .map_err(|_| ExhibitionServiceError::Persistence)?;
    let operation_id = ids.next_id();
    let draft_lease = image_drafts
        .reserve_many(&request.source_image_draft_ids, operation_id)
        .map_err(|_| {
            ExhibitionServiceError::Validation(BTreeMap::from([(
                "sourceImageDraftIds".into(),
                "invalid_or_unavailable_draft".into(),
            )]))
        })?;
    let (attachment_count, attachment_bytes) =
        crate::db::exhibition_repository::attachment_storage_stats(database)
            .await
            .map_err(map_repository)?;
    let database_bytes = std::fs::metadata(database.path())
        .map_err(|_| ExhibitionServiceError::Persistence)?
        .len();
    if database_bytes > 12 * 1024 * 1024
        || attachment_count + draft_lease.drafts().len() as u64 > 1_998
    {
        return Err(ExhibitionServiceError::Validation(BTreeMap::from([(
            "sourceImageDraftIds".into(),
            "local_dataset_limit_reached".into(),
        )])));
    }
    let (created_via, extraction_model, extraction_schema_version, receipt_lease) =
        match request.provenance {
            CreationProvenanceDto::Manual => (CreatedVia::Manual, None, None, None),
            CreationProvenanceDto::DeepSeek { receipt_id } => {
                let registry = receipt_registry.ok_or(ExhibitionServiceError::FeatureNotReady)?;
                let source_hash: [u8; 32] =
                    Sha256::digest(request.exhibition.original_text.as_bytes()).into();
                let lease = registry
                    .reserve(receipt_id, operation_id, source_hash, Instant::now())
                    .map_err(|_| ExhibitionServiceError::InvalidExtractionReceipt)?;
                (
                    CreatedVia::DeepseekConfirmed,
                    Some(lease.trusted_model().to_owned()),
                    Some(i64::from(lease.trusted_schema_version())),
                    Some(lease),
                )
            }
        };
    let record = NewExhibitionRecord {
        id: operation_id,
        exhibition: request.exhibition,
        created_via,
        lifecycle_status: LifecycleStatus::Active,
        archived_at_ms: None,
        extraction_model,
        extraction_schema_version,
        confirmed_at_ms: now,
        revision: 1,
        created_at_ms: now,
        updated_at_ms: now,
    };
    let published = crate::services::attachment_store::publish_drafts(
        draft_lease.drafts(),
        operation_id,
        attachments_root,
        now,
    )
    .map_err(|_| ExhibitionServiceError::Persistence)?;
    let new_attachment_bytes = published
        .records
        .iter()
        .map(|record| record.file_size)
        .sum::<u64>();
    if database_bytes + attachment_bytes + new_attachment_bytes > 1024 * 1024 * 1024 {
        published.compensate();
        return Err(ExhibitionServiceError::Validation(BTreeMap::from([(
            "sourceImageDraftIds".into(),
            "local_dataset_limit_reached".into(),
        )])));
    }
    let created = match crate::db::exhibition_repository::create_exhibition_with_attachments(
        database,
        record,
        published.records.clone(),
    )
    .await
    {
        Ok(created) => created,
        Err(error) => {
            published.compensate();
            return Err(map_repository(error));
        }
    };
    if let Some(lease) = receipt_lease {
        lease.consume_after_commit();
    }
    draft_lease.consume_after_database_commit();
    Ok(created)
}

pub async fn get_exhibition(
    database: &Database,
    id: Uuid,
) -> Result<ExhibitionDto, ExhibitionServiceError> {
    get_record(database, id).await.map_err(map_repository)
}

pub async fn list_exhibitions(
    database: &Database,
    request: ExhibitionListQuery,
) -> Result<ExhibitionPageDto, ExhibitionServiceError> {
    list_records(database, request)
        .await
        .map_err(map_repository)
}

pub async fn list_calendar_exhibitions(
    database: &Database,
    start_date: &str,
    end_date_exclusive: &str,
    include_archived: bool,
) -> Result<Vec<ExhibitionDto>, ExhibitionServiceError> {
    list_calendar_records(database, start_date, end_date_exclusive, include_archived)
        .await
        .map_err(map_repository)
}

pub async fn update_exhibition(
    database: &Database,
    write_gate: &Arc<DataWriteGate>,
    mut request: UpdateExhibitionRequestDto,
    clock: &dyn Clock,
) -> Result<ExhibitionDto, ExhibitionServiceError> {
    request
        .exhibition
        .validate_and_normalize()
        .map_err(ExhibitionServiceError::Validation)?;
    validate_revision(request.expected_revision)?;
    let now = clock
        .now_ms()
        .map_err(|_| ExhibitionServiceError::Persistence)?;
    let permit = write_gate.acquire().await;
    write_gate
        .verify(&permit)
        .map_err(|_| ExhibitionServiceError::Persistence)?;
    update_record(
        database,
        request.id,
        request.expected_revision,
        request.exhibition,
        now,
    )
    .await
    .map_err(map_repository)
}

pub async fn set_exhibition_lifecycle(
    database: &Database,
    write_gate: &Arc<DataWriteGate>,
    request: SetExhibitionLifecycleRequestDto,
    clock: &dyn Clock,
) -> Result<ExhibitionDto, ExhibitionServiceError> {
    validate_revision(request.expected_revision)?;
    let now = clock
        .now_ms()
        .map_err(|_| ExhibitionServiceError::Persistence)?;
    let permit = write_gate.acquire().await;
    write_gate
        .verify(&permit)
        .map_err(|_| ExhibitionServiceError::Persistence)?;
    lifecycle_record(
        database,
        request.id,
        request.expected_revision,
        request.lifecycle_status,
        now,
    )
    .await
    .map_err(map_repository)
}

pub async fn set_exhibition_archived(
    database: &Database,
    write_gate: &Arc<DataWriteGate>,
    request: SetExhibitionArchivedRequestDto,
    clock: &dyn Clock,
) -> Result<ExhibitionDto, ExhibitionServiceError> {
    validate_revision(request.expected_revision)?;
    let now = clock
        .now_ms()
        .map_err(|_| ExhibitionServiceError::Persistence)?;
    let archived_at_ms = request.archived.then_some(now);
    let permit = write_gate.acquire().await;
    write_gate
        .verify(&permit)
        .map_err(|_| ExhibitionServiceError::Persistence)?;
    archive_record(
        database,
        request.id,
        request.expected_revision,
        archived_at_ms,
        now,
    )
    .await
    .map_err(map_repository)
}

pub async fn delete_exhibition(
    database: &Database,
    write_gate: &Arc<DataWriteGate>,
    attachments_root: &Path,
    request: DeleteExhibitionRequestDto,
) -> Result<DeleteExhibitionResultDto, ExhibitionServiceError> {
    validate_revision(request.expected_revision)?;
    let permit = write_gate.acquire().await;
    write_gate
        .verify(&permit)
        .map_err(|_| ExhibitionServiceError::Persistence)?;
    let attachment_paths = delete_record(database, request.id, request.expected_revision)
        .await
        .map_err(map_repository)?;
    let cleanup_warning_count = attachment_paths
        .into_iter()
        .filter(|relative| cleanup_attachment(attachments_root, relative).is_err())
        .count() as u32;
    Ok(DeleteExhibitionResultDto {
        cleanup_warning_count,
    })
}

fn cleanup_attachment(root: &Path, relative: &str) -> Result<(), ()> {
    let relative_path = Path::new(relative);
    if relative_path.components().count() != 1
        || relative_path.extension().and_then(|value| value.to_str()) != Some("webp")
        || relative_path
            .file_stem()
            .and_then(|value| value.to_str())
            .and_then(|value| Uuid::parse_str(value).ok())
            .is_none()
    {
        return Err(());
    }
    let path: PathBuf = root.join(relative_path);
    match std::fs::remove_file(path) {
        Ok(()) => Ok(()),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Err(()),
        Err(_) => Err(()),
    }
}

fn validate_revision(revision: u32) -> Result<(), ExhibitionServiceError> {
    if revision >= 1 {
        Ok(())
    } else {
        Err(ExhibitionServiceError::Validation(BTreeMap::from([(
            "expectedRevision".into(),
            "invalid_revision".into(),
        )])))
    }
}

fn map_repository(error: ExhibitionRepositoryError) -> ExhibitionServiceError {
    match error {
        ExhibitionRepositoryError::InvalidListLimit => ExhibitionServiceError::Validation(
            BTreeMap::from([("limit".into(), "invalid_list_limit".into())]),
        ),
        ExhibitionRepositoryError::NotFound => ExhibitionServiceError::NotFound,
        ExhibitionRepositoryError::RevisionConflict => ExhibitionServiceError::RevisionConflict,
        ExhibitionRepositoryError::Persistence => ExhibitionServiceError::Persistence,
    }
}
