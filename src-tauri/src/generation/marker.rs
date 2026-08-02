use crate::app_paths::AppPaths;
use crate::durable_fs::{DurableFs, StorageError};
use serde::{Deserialize, Serialize};
use std::fs::{self, OpenOptions};
use std::io::Write;
use uuid::Uuid;

#[derive(Clone, Debug, Deserialize, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub struct ActiveGenerationMarkerV1 {
    pub format_version: u32,
    pub generation_id: Uuid,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MarkerWriteStage {
    Write,
    ReopenVerify,
}

pub fn read_active_marker(paths: &AppPaths) -> Result<ActiveGenerationMarkerV1, StorageError> {
    let bytes = fs::read(paths.active_marker())?;
    Ok(serde_json::from_slice(&bytes)?)
}

pub fn write_active_marker(
    paths: &AppPaths,
    durable_fs: &dyn DurableFs,
    marker: &ActiveGenerationMarkerV1,
) -> Result<(), StorageError> {
    write_active_marker_with_hook(paths, durable_fs, marker, |_| Ok(()))
}

/// The hook exists solely to exercise failure boundaries in integration tests.
pub fn write_active_marker_with_hook<F>(
    paths: &AppPaths,
    durable_fs: &dyn DurableFs,
    marker: &ActiveGenerationMarkerV1,
    mut before_stage: F,
) -> Result<(), StorageError>
where
    F: FnMut(MarkerWriteStage) -> Result<(), StorageError>,
{
    fs::create_dir_all(paths.store())?;
    let temporary = paths
        .store()
        .join(format!(".active-generation-{}.tmp", Uuid::now_v7()));
    let encoded = serde_json::to_vec_pretty(marker)?;
    {
        let mut file = OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&temporary)?;
        before_stage(MarkerWriteStage::Write)?;
        file.write_all(&encoded)?;
        file.write_all(b"\n")?;
        durable_fs.flush_file(&file)?;
    }
    before_stage(MarkerWriteStage::ReopenVerify)?;
    let verified: ActiveGenerationMarkerV1 = serde_json::from_slice(&fs::read(&temporary)?)?;
    if verified != *marker || verified.format_version != 1 {
        return Err(StorageError::InvalidMarker);
    }
    durable_fs.replace_atomically(&temporary, paths.active_marker())
}
