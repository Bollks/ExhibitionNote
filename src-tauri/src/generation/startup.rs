use crate::app_paths::{AppPaths, GenerationLayout};
use crate::generation::marker::read_active_marker;
use std::fs;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RecoveryReason {
    DataTracesWithoutMarker,
    InvalidMarker,
    UnsupportedMarkerVersion,
    MissingOrInvalidGeneration,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum GenerationDiscovery {
    FirstRun,
    Active(GenerationLayout),
    RecoveryRequired(RecoveryReason),
}

/// Discovers state without creating or mutating any files.
pub fn discover(paths: &AppPaths) -> GenerationDiscovery {
    if !paths.active_marker.exists() {
        return if data_traces_exist(paths) {
            GenerationDiscovery::RecoveryRequired(RecoveryReason::DataTracesWithoutMarker)
        } else {
            GenerationDiscovery::FirstRun
        };
    }

    let marker = match read_active_marker(paths) {
        Ok(marker) => marker,
        Err(_) => return GenerationDiscovery::RecoveryRequired(RecoveryReason::InvalidMarker),
    };
    if marker.format_version != 1 {
        return GenerationDiscovery::RecoveryRequired(RecoveryReason::UnsupportedMarkerVersion);
    }
    let layout = paths.generation(marker.generation_id);
    if valid_generation(&layout) {
        GenerationDiscovery::Active(layout)
    } else {
        GenerationDiscovery::RecoveryRequired(RecoveryReason::MissingOrInvalidGeneration)
    }
}

fn data_traces_exist(paths: &AppPaths) -> bool {
    path_has_entries(&paths.generations)
        || path_has_entries(&paths.backups)
        || paths.restore_journal.exists()
        || paths.root.join("exhibition-note.sqlite3").exists()
}

fn path_has_entries(path: &std::path::Path) -> bool {
    match fs::read_dir(path) {
        Ok(mut entries) => entries.next().is_some(),
        Err(_) => path.exists(),
    }
}

fn valid_generation(layout: &GenerationLayout) -> bool {
    let Ok(metadata) = fs::symlink_metadata(&layout.root) else {
        return false;
    };
    metadata.is_dir()
        && !is_reparse_point(&metadata)
        && expected_file(&layout.database)
        && expected_directory(&layout.attachments)
}

fn expected_file(path: &std::path::Path) -> bool {
    let Ok(metadata) = fs::symlink_metadata(path) else {
        return false;
    };
    metadata.is_file() && !is_reparse_point(&metadata)
}

fn expected_directory(path: &std::path::Path) -> bool {
    let Ok(metadata) = fs::symlink_metadata(path) else {
        return false;
    };
    metadata.is_dir() && !is_reparse_point(&metadata)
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
