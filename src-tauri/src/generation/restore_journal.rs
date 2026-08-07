use crate::app_paths::AppPaths;
use crate::durable_fs::{DurableFs, PlatformDurableFs};
use serde::{Deserialize, Serialize};
use std::fs::OpenOptions;
use std::io::Write;
use uuid::Uuid;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RestoreJournalState {
    Prepared,
    CandidateReady,
    MarkerSwitched,
    Verified,
    RolledBack,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub struct RestoreJournalV1 {
    pub format_version: u32,
    pub operation_id: Uuid,
    pub old_generation_id: Uuid,
    pub new_generation_id: Uuid,
    pub source_file_name: String,
    pub pre_restore_backup_file_name: String,
    pub state: RestoreJournalState,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RestoreJournalError;

impl RestoreJournalV1 {
    pub fn transition(&mut self, next: RestoreJournalState) -> Result<(), RestoreJournalError> {
        let valid = matches!(
            (self.state, next),
            (
                RestoreJournalState::Prepared,
                RestoreJournalState::CandidateReady
            ) | (
                RestoreJournalState::CandidateReady,
                RestoreJournalState::MarkerSwitched
            ) | (
                RestoreJournalState::MarkerSwitched,
                RestoreJournalState::Verified
            ) | (
                RestoreJournalState::Prepared,
                RestoreJournalState::RolledBack
            ) | (
                RestoreJournalState::CandidateReady,
                RestoreJournalState::RolledBack
            ) | (
                RestoreJournalState::MarkerSwitched,
                RestoreJournalState::RolledBack
            )
        );
        if !valid {
            return Err(RestoreJournalError);
        }
        self.state = next;
        Ok(())
    }
}

pub fn reconcile_interrupted_restore(paths: &AppPaths) -> Result<(), RestoreJournalError> {
    if !paths.restore_journal().exists() {
        return Ok(());
    }
    let bytes = std::fs::read(paths.restore_journal()).map_err(|_| RestoreJournalError)?;
    let journal: RestoreJournalV1 =
        serde_json::from_slice(&bytes).map_err(|_| RestoreJournalError)?;
    if journal.format_version != 1 {
        return Err(RestoreJournalError);
    }
    let marker =
        crate::generation::marker::read_active_marker(paths).map_err(|_| RestoreJournalError)?;
    let active_is_old = marker.generation_id == journal.old_generation_id;
    let active_is_new = marker.generation_id == journal.new_generation_id;
    let acceptable = match journal.state {
        RestoreJournalState::Prepared => active_is_old,
        RestoreJournalState::CandidateReady => active_is_old || active_is_new,
        RestoreJournalState::MarkerSwitched => active_is_old || active_is_new,
        RestoreJournalState::Verified => active_is_new,
        RestoreJournalState::RolledBack => active_is_old,
    };
    if !acceptable {
        return Err(RestoreJournalError);
    }
    let active = paths.generation(marker.generation_id);
    crate::db::verify_database(
        &active.database,
        &crate::db::DatabaseVerificationPolicy::current(),
    )
    .map_err(|_| RestoreJournalError)?;
    std::fs::remove_file(paths.restore_journal()).map_err(|_| RestoreJournalError)
}

pub fn write_restore_journal(
    paths: &AppPaths,
    journal: &RestoreJournalV1,
) -> Result<(), RestoreJournalError> {
    std::fs::create_dir_all(paths.store()).map_err(|_| RestoreJournalError)?;
    let temp = paths
        .store()
        .join(format!(".restore-journal-{}.tmp", journal.operation_id));
    let mut file = OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&temp)
        .map_err(|_| RestoreJournalError)?;
    file.write_all(&serde_json::to_vec(journal).map_err(|_| RestoreJournalError)?)
        .map_err(|_| RestoreJournalError)?;
    PlatformDurableFs
        .flush_file(&file)
        .map_err(|_| RestoreJournalError)?;
    drop(file);
    let parsed: RestoreJournalV1 =
        serde_json::from_slice(&std::fs::read(&temp).map_err(|_| RestoreJournalError)?)
            .map_err(|_| RestoreJournalError)?;
    if parsed != *journal {
        let _ = std::fs::remove_file(&temp);
        return Err(RestoreJournalError);
    }
    PlatformDurableFs
        .replace_atomically(&temp, paths.restore_journal())
        .map_err(|_| RestoreJournalError)
}
