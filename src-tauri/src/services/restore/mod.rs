use crate::artifact::archive::{extract_verified_archive, validate_archive};
use crate::artifact::manifest::{ArtifactKind, BackupKind};
use crate::db::{DatabaseVerificationPolicy, verify_database};
use crate::durable_fs::{DurableFs, PlatformDurableFs};
use crate::generation::marker::{ActiveGenerationMarkerV1, write_active_marker};
use crate::generation::restore_journal::{
    RestoreJournalState, RestoreJournalV1, write_restore_journal,
};
use crate::services::backup::{self, valid_backup_name};
use crate::state::RuntimeServices;
use serde::Serialize;
use std::fs;
use uuid::Uuid;

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RestoreResultDto {
    pub restart_required: bool,
    pub restored_backup_file_name: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RestoreError {
    InvalidSource,
    BackupFailed,
    Persistence,
}

pub async fn restore_backup(
    services: &RuntimeServices,
    file_name: &str,
) -> Result<RestoreResultDto, RestoreError> {
    if !valid_backup_name(file_name) {
        return Err(RestoreError::InvalidSource);
    }
    let source = services.paths.backups().join(file_name);
    validate_archive(&source, ArtifactKind::Backup).map_err(|_| RestoreError::InvalidSource)?;
    let permit = services.write_gate.acquire().await;
    services
        .write_gate
        .verify(&permit)
        .map_err(|_| RestoreError::Persistence)?;
    let safety = backup::create_backup_with_permit(services, &permit, BackupKind::PreRestore)
        .await
        .map_err(|_| RestoreError::BackupFailed)?;
    let operation_id = Uuid::now_v7();
    let new_generation_id = Uuid::now_v7();
    let staging = services
        .paths
        .staging()
        .join(format!("restore-{operation_id}"));
    extract_verified_archive(&source, ArtifactKind::Backup, &staging)
        .map_err(|_| RestoreError::InvalidSource)?;
    fs::rename(
        staging.join("database.sqlite3"),
        staging.join("exhibition-note.sqlite3"),
    )
    .map_err(|_| RestoreError::Persistence)?;
    if !staging.join("attachments").exists() {
        fs::create_dir(staging.join("attachments")).map_err(|_| RestoreError::Persistence)?;
    }
    verify_database(
        &staging.join("exhibition-note.sqlite3"),
        &DatabaseVerificationPolicy::current(),
    )
    .map_err(|_| RestoreError::InvalidSource)?;
    let mut journal = RestoreJournalV1 {
        format_version: 1,
        operation_id,
        old_generation_id: services.generation.id,
        new_generation_id,
        source_file_name: file_name.into(),
        pre_restore_backup_file_name: safety.file_name,
        state: RestoreJournalState::Prepared,
    };
    write_restore_journal(&services.paths, &journal).map_err(|_| RestoreError::Persistence)?;
    let final_generation = services.paths.generation(new_generation_id);
    PlatformDurableFs
        .publish_new(&staging, &final_generation.root)
        .map_err(|_| RestoreError::Persistence)?;
    journal
        .transition(RestoreJournalState::CandidateReady)
        .map_err(|_| RestoreError::Persistence)?;
    write_restore_journal(&services.paths, &journal).map_err(|_| RestoreError::Persistence)?;
    write_active_marker(
        &services.paths,
        &PlatformDurableFs,
        &ActiveGenerationMarkerV1 {
            format_version: 1,
            generation_id: new_generation_id,
        },
    )
    .map_err(|_| RestoreError::Persistence)?;
    journal
        .transition(RestoreJournalState::MarkerSwitched)
        .map_err(|_| RestoreError::Persistence)?;
    write_restore_journal(&services.paths, &journal).map_err(|_| RestoreError::Persistence)?;
    verify_database(
        &final_generation.database,
        &DatabaseVerificationPolicy::current(),
    )
    .map_err(|_| RestoreError::Persistence)?;
    journal
        .transition(RestoreJournalState::Verified)
        .map_err(|_| RestoreError::Persistence)?;
    write_restore_journal(&services.paths, &journal).map_err(|_| RestoreError::Persistence)?;
    fs::remove_file(services.paths.restore_journal()).map_err(|_| RestoreError::Persistence)?;
    Ok(RestoreResultDto {
        restart_required: true,
        restored_backup_file_name: file_name.into(),
    })
}
