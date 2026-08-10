use crate::app_paths::{AppPaths, GenerationLayout};
use crate::db::{
    DatabaseVerificationPolicy, MigrationAuthorization, apply_pending_migrations, open_database,
    verify_database,
};
use crate::durable_fs::{DurableFs, StorageError};
use crate::generation::marker::read_active_marker;
use crate::generation::marker::{ActiveGenerationMarkerV1, write_active_marker};
use crate::state::RuntimeServices;
use crate::write_gate::DataWriteGate;
use std::fs;
use std::time::{SystemTime, UNIX_EPOCH};
use uuid::Uuid;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RecoveryReason {
    RestoreJournalPresent,
    DataTracesWithoutMarker,
    InvalidMarker,
    UnsupportedMarkerVersion,
    MissingOrInvalidGeneration,
    StartupFailed,
    RestartRequired,
}

impl RecoveryReason {
    pub const fn code(&self) -> &'static str {
        match self {
            Self::RestoreJournalPresent => "restore_journal_present",
            Self::DataTracesWithoutMarker => "data_traces_without_marker",
            Self::InvalidMarker => "invalid_marker",
            Self::UnsupportedMarkerVersion => "unsupported_marker_version",
            Self::MissingOrInvalidGeneration => "missing_or_invalid_generation",
            Self::StartupFailed => "startup_failed",
            Self::RestartRequired => "restart_required",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum GenerationDiscovery {
    FirstRun,
    Active(GenerationLayout),
    RecoveryRequired(RecoveryReason),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StartupBoundary {
    Discover,
    CreateStaging,
    CreateAttachments,
    InitializeDatabase,
    VerifyDatabase,
    PublishGeneration,
    PublishMarker,
    ReopenActive,
}

#[derive(Debug)]
pub struct StartupError {
    pub code: &'static str,
    pub reason: RecoveryReason,
}

impl StartupError {
    fn storage() -> Self {
        Self {
            code: "startup_storage_failed",
            reason: RecoveryReason::StartupFailed,
        }
    }

    fn database() -> Self {
        Self {
            code: "startup_database_failed",
            reason: RecoveryReason::StartupFailed,
        }
    }
}

/// Reconciles disk state before exposing an active, writable runtime.
pub async fn reconcile_startup(
    paths: &AppPaths,
    durable_fs: &dyn DurableFs,
) -> Result<RuntimeServices, StartupError> {
    reconcile_startup_with_hook(paths, durable_fs, |_| Ok(())).await
}

pub async fn reconcile_startup_with_hook<F>(
    paths: &AppPaths,
    durable_fs: &dyn DurableFs,
    mut at_boundary: F,
) -> Result<RuntimeServices, StartupError>
where
    F: FnMut(StartupBoundary) -> Result<(), StorageError>,
{
    crate::generation::restore_journal::reconcile_interrupted_restore(paths)
        .map_err(|_| StartupError::storage())?;
    at_boundary(StartupBoundary::Discover).map_err(|_| StartupError::storage())?;
    let generation = match discover(paths) {
        GenerationDiscovery::FirstRun => {
            create_and_publish_first_generation(paths, durable_fs, &mut at_boundary)?
        }
        GenerationDiscovery::Active(generation) => {
            at_boundary(StartupBoundary::VerifyDatabase).map_err(|_| StartupError::storage())?;
            verify_database(&generation.database, &DatabaseVerificationPolicy::current())
                .map_err(|_| StartupError::database())?;
            generation
        }
        GenerationDiscovery::RecoveryRequired(reason) => {
            return Err(StartupError {
                code: reason.code(),
                reason,
            });
        }
    };

    at_boundary(StartupBoundary::ReopenActive).map_err(|_| StartupError::storage())?;
    let database = open_database(generation.database.clone())
        .await
        .map_err(|_| StartupError::database())?;
    #[cfg(feature = "ocr")]
    {
        let referenced = crate::db::exhibition_repository::all_attachment_relative_paths(&database)
            .await
            .map_err(|_| StartupError::database())?;
        crate::services::attachment_store::quarantine_orphan_files(
            &generation.attachments,
            paths.quarantine(),
            &referenced,
        )
        .map_err(|_| StartupError::storage())?;
    }
    #[cfg(feature = "ocr")]
    let image_drafts = std::sync::Arc::new(
        crate::services::image_drafts::ImageDraftRegistry::open(
            paths.staging().join("image-drafts"),
            paths.quarantine(),
        )
        .map_err(|_| StartupError::storage())?,
    );
    Ok(RuntimeServices {
        paths: paths.clone(),
        generation,
        database,
        write_gate: DataWriteGate::new(),
        backup_running: std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false)),
        import_sessions: std::sync::Arc::new(crate::transfer::ImportSessionRegistry::default()),
        #[cfg(feature = "ocr")]
        image_drafts,
    })
}

fn create_and_publish_first_generation<F>(
    paths: &AppPaths,
    durable_fs: &dyn DurableFs,
    at_boundary: &mut F,
) -> Result<GenerationLayout, StartupError>
where
    F: FnMut(StartupBoundary) -> Result<(), StorageError>,
{
    at_boundary(StartupBoundary::CreateStaging).map_err(|_| StartupError::storage())?;
    fs::create_dir_all(paths.staging()).map_err(|_| StartupError::storage())?;
    let id = Uuid::now_v7();
    let staging = GenerationLayout {
        id,
        root: paths.staging().join(id.to_string()),
        database: paths
            .staging()
            .join(id.to_string())
            .join("exhibition-note.sqlite3"),
        attachments: paths.staging().join(id.to_string()).join("attachments"),
    };
    fs::create_dir(&staging.root).map_err(|_| StartupError::storage())?;

    at_boundary(StartupBoundary::CreateAttachments).map_err(|_| StartupError::storage())?;
    fs::create_dir(&staging.attachments).map_err(|_| StartupError::storage())?;

    at_boundary(StartupBoundary::InitializeDatabase).map_err(|_| StartupError::storage())?;
    let mut connection =
        rusqlite::Connection::open(&staging.database).map_err(|_| StartupError::database())?;
    apply_pending_migrations(
        &mut connection,
        env!("CARGO_PKG_VERSION"),
        MigrationAuthorization::FreshDatabase,
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_err(|_| StartupError::database())?
            .as_millis() as i64,
    )
    .map_err(|_| StartupError::database())?;
    drop(connection);

    at_boundary(StartupBoundary::VerifyDatabase).map_err(|_| StartupError::storage())?;
    verify_database(&staging.database, &DatabaseVerificationPolicy::current())
        .map_err(|_| StartupError::database())?;

    at_boundary(StartupBoundary::PublishGeneration).map_err(|_| StartupError::storage())?;
    fs::create_dir_all(paths.generations()).map_err(|_| StartupError::storage())?;
    let published = paths.generation(id);
    durable_fs
        .publish_new(&staging.root, &published.root)
        .map_err(|_| StartupError::storage())?;

    at_boundary(StartupBoundary::PublishMarker).map_err(|_| StartupError::storage())?;
    write_active_marker(
        paths,
        durable_fs,
        &ActiveGenerationMarkerV1 {
            format_version: 1,
            generation_id: id,
        },
    )
    .map_err(|_| StartupError::storage())?;
    Ok(published)
}

/// Discovers state without creating or mutating any files.
pub fn discover(paths: &AppPaths) -> GenerationDiscovery {
    if restore_journal_present(paths) {
        return GenerationDiscovery::RecoveryRequired(RecoveryReason::RestoreJournalPresent);
    }

    if !paths.active_marker().exists() {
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
    path_has_entries(paths.generations())
        || path_has_entries(paths.staging())
        || path_has_entries(paths.backups())
        || paths.root().join("exhibition-note.sqlite3").exists()
}

fn restore_journal_present(paths: &AppPaths) -> bool {
    match fs::symlink_metadata(paths.restore_journal()) {
        Ok(_) => true,
        Err(error) => error.kind() != std::io::ErrorKind::NotFound,
    }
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
