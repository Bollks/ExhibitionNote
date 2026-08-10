use crate::artifact::archive::{build_store_archive, validate_archive};
use crate::artifact::manifest::{ArtifactKind, ArtifactManifestV1, BackupKind, ManifestEntryV1};
use crate::db::backup_repository::{attachment_paths, create_vacuum_snapshot, schema_version};
use crate::db::{DatabaseVerificationPolicy, verify_database};
use crate::durable_fs::{DurableFs, PlatformDurableFs};
use crate::state::RuntimeServices;
use serde::Serialize;
use sha2::{Digest, Sha256};
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::Ordering;
use std::time::{SystemTime, UNIX_EPOCH};
use uuid::Uuid;

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BackupSummaryDto {
    pub file_name: String,
    pub kind: BackupKind,
    pub created_at_ms: i64,
    pub byte_count: u64,
    pub verified: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BackupError {
    AlreadyRunning,
    InvalidName,
    InvalidArchive,
    Persistence,
}

struct RunningGuard<'a>(&'a std::sync::atomic::AtomicBool);
impl Drop for RunningGuard<'_> {
    fn drop(&mut self) {
        self.0.store(false, Ordering::Release);
    }
}

pub async fn create_backup(
    services: &RuntimeServices,
    kind: BackupKind,
) -> Result<BackupSummaryDto, BackupError> {
    if services.backup_running.swap(true, Ordering::AcqRel) {
        return Err(BackupError::AlreadyRunning);
    }
    let _running = RunningGuard(&services.backup_running);
    let permit = services.write_gate.acquire().await;
    services
        .write_gate
        .verify(&permit)
        .map_err(|_| BackupError::Persistence)?;
    create_backup_with_lock(services, kind).await
}

pub async fn create_backup_with_permit(
    services: &RuntimeServices,
    permit: &crate::write_gate::DataWritePermit,
    kind: BackupKind,
) -> Result<BackupSummaryDto, BackupError> {
    services
        .write_gate
        .verify(permit)
        .map_err(|_| BackupError::Persistence)?;
    if services.backup_running.swap(true, Ordering::AcqRel) {
        return Err(BackupError::AlreadyRunning);
    }
    let _running = RunningGuard(&services.backup_running);
    create_backup_with_lock(services, kind).await
}

async fn create_backup_with_lock(
    services: &RuntimeServices,
    kind: BackupKind,
) -> Result<BackupSummaryDto, BackupError> {
    fs::create_dir_all(services.paths.backups()).map_err(|_| BackupError::Persistence)?;
    let operation = Uuid::now_v7();
    let staging = services.paths.staging().join(format!("backup-{operation}"));
    let staged_attachments = staging.join("attachments");
    fs::create_dir_all(&staged_attachments).map_err(|_| BackupError::Persistence)?;
    let snapshot = staging.join("database.sqlite3");
    create_vacuum_snapshot(&services.database, snapshot.clone())
        .await
        .map_err(|_| BackupError::Persistence)?;
    flush_and_verify_file(&snapshot)?;
    verify_database(&snapshot, &DatabaseVerificationPolicy::current())
        .map_err(|_| BackupError::Persistence)?;
    let mut payloads = vec![("database.sqlite3".to_owned(), snapshot.clone())];
    for relative in attachment_paths(&services.database)
        .await
        .map_err(|_| BackupError::Persistence)?
    {
        validate_attachment_name(&relative)?;
        let source = services.generation.attachments.join(&relative);
        let destination = staged_attachments.join(&relative);
        copy_verified(&source, &destination)?;
        payloads.push((format!("attachments/{relative}"), destination));
    }
    let created_at_ms = now_ms()?;
    let entries = payloads
        .iter()
        .map(|(relative_path, path)| manifest_entry(relative_path.clone(), path))
        .collect::<Result<Vec<_>, _>>()?;
    let manifest = ArtifactManifestV1 {
        format_version: 1,
        artifact_kind: ArtifactKind::Backup,
        app_version: env!("CARGO_PKG_VERSION").into(),
        database_schema_version: schema_version(&services.database)
            .await
            .map_err(|_| BackupError::Persistence)?,
        created_at_ms,
        backup_kind: Some(kind),
        entries,
    };
    let file_name = format!(
        "backup-{}-{created_at_ms}-{operation}.exhibitionnote.zip",
        kind.file_token()
    );
    let final_path = services.paths.backups().join(&file_name);
    let temp_path = services.paths.backups().join(format!(".{operation}.tmp"));
    build_store_archive(&manifest, &payloads, &temp_path).map_err(|_| BackupError::Persistence)?;
    validate_archive(&temp_path, ArtifactKind::Backup).map_err(|_| BackupError::InvalidArchive)?;
    PlatformDurableFs
        .publish_new(&temp_path, &final_path)
        .map_err(|_| BackupError::Persistence)?;
    let verified = validate_archive(&final_path, ArtifactKind::Backup)
        .map_err(|_| BackupError::InvalidArchive)?;
    cleanup_staging(&staging, &payloads);
    Ok(BackupSummaryDto {
        file_name,
        kind: verified.backup_kind.ok_or(BackupError::InvalidArchive)?,
        created_at_ms,
        byte_count: fs::metadata(final_path)
            .map_err(|_| BackupError::Persistence)?
            .len(),
        verified: true,
    })
}

pub fn list_backups(services: &RuntimeServices) -> Result<Vec<BackupSummaryDto>, BackupError> {
    fs::create_dir_all(services.paths.backups()).map_err(|_| BackupError::Persistence)?;
    let mut result = Vec::new();
    for entry in fs::read_dir(services.paths.backups()).map_err(|_| BackupError::Persistence)? {
        let entry = entry.map_err(|_| BackupError::Persistence)?;
        let name = entry.file_name().to_string_lossy().to_string();
        if !valid_backup_name(&name) {
            continue;
        }
        let metadata = fs::symlink_metadata(entry.path()).map_err(|_| BackupError::Persistence)?;
        if !metadata.is_file() || is_reparse_point(&metadata) {
            continue;
        }
        if let Ok(manifest) = validate_archive(&entry.path(), ArtifactKind::Backup)
            && let Some(kind) = manifest.backup_kind
        {
            result.push(BackupSummaryDto {
                file_name: name,
                kind,
                created_at_ms: manifest.created_at_ms,
                byte_count: metadata.len(),
                verified: true,
            });
        }
    }
    result.sort_by_key(|item| std::cmp::Reverse(item.created_at_ms));
    Ok(result)
}

pub fn verify_named_backup(
    services: &RuntimeServices,
    file_name: &str,
) -> Result<BackupSummaryDto, BackupError> {
    if !valid_backup_name(file_name) {
        return Err(BackupError::InvalidName);
    }
    let path = services.paths.backups().join(file_name);
    let manifest =
        validate_archive(&path, ArtifactKind::Backup).map_err(|_| BackupError::InvalidArchive)?;
    Ok(BackupSummaryDto {
        file_name: file_name.into(),
        kind: manifest.backup_kind.ok_or(BackupError::InvalidArchive)?,
        created_at_ms: manifest.created_at_ms,
        byte_count: fs::metadata(path)
            .map_err(|_| BackupError::Persistence)?
            .len(),
        verified: true,
    })
}

pub fn delete_named_backup(services: &RuntimeServices, file_name: &str) -> Result<(), BackupError> {
    verify_named_backup(services, file_name)?;
    fs::remove_file(services.paths.backups().join(file_name)).map_err(|_| BackupError::Persistence)
}

pub fn automatic_backup_due(services: &RuntimeServices, now_ms: i64) -> Result<bool, BackupError> {
    let latest = list_backups(services)?
        .into_iter()
        .filter(|item| item.kind == BackupKind::Automatic)
        .map(|item| item.created_at_ms)
        .max();
    Ok(latest.is_none_or(|last| now_ms.saturating_sub(last) >= 24 * 60 * 60 * 1_000))
}

pub fn apply_retention(
    services: &RuntimeServices,
    daily: usize,
    weekly: usize,
    safety: usize,
) -> Result<(), BackupError> {
    use chrono::{Datelike, TimeZone, Utc};
    let backups = list_backups(services)?;
    let mut keep = std::collections::HashSet::new();
    let mut days = std::collections::HashSet::new();
    let mut weeks = std::collections::HashSet::new();
    for item in backups
        .iter()
        .filter(|item| item.kind == BackupKind::Automatic)
    {
        let Some(time) = Utc.timestamp_millis_opt(item.created_at_ms).single() else {
            continue;
        };
        if days.len() < daily && days.insert(time.date_naive()) {
            keep.insert(item.file_name.clone());
        }
        let iso = time.iso_week();
        if weeks.len() < weekly && weeks.insert((iso.year(), iso.week())) {
            keep.insert(item.file_name.clone());
        }
    }
    for kind in [
        BackupKind::PreMigration,
        BackupKind::PreImport,
        BackupKind::PreRestore,
    ] {
        for item in backups.iter().filter(|item| item.kind == kind).take(safety) {
            keep.insert(item.file_name.clone());
        }
    }
    for item in backups {
        if item.kind != BackupKind::Manual && !keep.contains(&item.file_name) {
            fs::remove_file(services.paths.backups().join(item.file_name))
                .map_err(|_| BackupError::Persistence)?;
        }
    }
    Ok(())
}

pub fn valid_backup_name(value: &str) -> bool {
    value.starts_with("backup-")
        && value.ends_with(".exhibitionnote.zip")
        && !value.contains('/')
        && !value.contains('\\')
        && value.len() <= 180
}

fn manifest_entry(relative_path: String, path: &Path) -> Result<ManifestEntryV1, BackupError> {
    let bytes = fs::read(path).map_err(|_| BackupError::Persistence)?;
    Ok(ManifestEntryV1 {
        relative_path,
        byte_length: bytes.len() as u64,
        sha256: format!("{:x}", Sha256::digest(bytes)),
    })
}

fn copy_verified(source: &Path, destination: &Path) -> Result<(), BackupError> {
    let metadata = fs::symlink_metadata(source).map_err(|_| BackupError::Persistence)?;
    if !metadata.is_file() || is_reparse_point(&metadata) {
        return Err(BackupError::Persistence);
    }
    let bytes = fs::read(source).map_err(|_| BackupError::Persistence)?;
    let mut output = OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(destination)
        .map_err(|_| BackupError::Persistence)?;
    output
        .write_all(&bytes)
        .map_err(|_| BackupError::Persistence)?;
    output.sync_all().map_err(|_| BackupError::Persistence)?;
    drop(output);
    let copied = fs::read(destination).map_err(|_| BackupError::Persistence)?;
    if Sha256::digest(bytes) != Sha256::digest(copied) {
        return Err(BackupError::Persistence);
    }
    Ok(())
}

fn flush_and_verify_file(path: &Path) -> Result<(), BackupError> {
    let file = OpenOptions::new()
        .read(true)
        .write(true)
        .open(path)
        .map_err(|_| BackupError::Persistence)?;
    PlatformDurableFs
        .flush_file(&file)
        .map_err(|_| BackupError::Persistence)?;
    drop(file);
    if !fs::symlink_metadata(path)
        .map_err(|_| BackupError::Persistence)?
        .is_file()
    {
        return Err(BackupError::Persistence);
    }
    Ok(())
}

fn validate_attachment_name(value: &str) -> Result<(), BackupError> {
    let path = Path::new(value);
    if path.components().count() != 1
        || path.extension().and_then(|v| v.to_str()) != Some("webp")
        || path
            .file_stem()
            .and_then(|v| v.to_str())
            .and_then(|v| Uuid::parse_str(v).ok())
            .is_none()
    {
        return Err(BackupError::Persistence);
    }
    Ok(())
}

fn cleanup_staging(staging: &Path, payloads: &[(String, PathBuf)]) {
    for (_, path) in payloads {
        let _ = fs::remove_file(path);
    }
    let _ = fs::remove_dir(staging.join("attachments"));
    let _ = fs::remove_dir(staging);
}

fn now_ms() -> Result<i64, BackupError> {
    Ok(SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_err(|_| BackupError::Persistence)?
        .as_millis() as i64)
}

#[cfg(windows)]
fn is_reparse_point(metadata: &fs::Metadata) -> bool {
    use std::os::windows::fs::MetadataExt;
    metadata.file_attributes() & 0x400 != 0
}
#[cfg(not(windows))]
fn is_reparse_point(_metadata: &fs::Metadata) -> bool {
    false
}
