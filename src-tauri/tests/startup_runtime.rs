use exhibition_note_lib::app_paths::AppPaths;
use exhibition_note_lib::durable_fs::{DurableFs, StorageError};
use exhibition_note_lib::generation::marker::read_active_marker;
use exhibition_note_lib::generation::startup::{
    StartupBoundary, reconcile_startup, reconcile_startup_with_hook,
};
use exhibition_note_lib::state::{AppState, RuntimeMode};
use std::fs::File;
use std::path::Path;
use std::path::PathBuf;
use tempfile::tempdir;

struct BoundaryFailure(StartupBoundary);

fn paths(root: PathBuf) -> AppPaths {
    let store = root.join("store");
    AppPaths {
        generations: store.join("generations"),
        active_marker: store.join("active-generation.json"),
        restore_journal: store.join("restore-journal.json"),
        staging: root.join("staging"),
        quarantine: root.join("quarantine"),
        backups: root.join("backups"),
        logs: root.join("logs"),
        store,
        root,
    }
}

impl DurableFs for BoundaryFailure {
    fn flush_file(&self, _file: &File) -> Result<(), StorageError> {
        if self.0 == StartupBoundary::PublishMarker {
            Err(StorageError::injected())
        } else {
            Ok(())
        }
    }

    fn publish_new(&self, source: &Path, destination: &Path) -> Result<(), StorageError> {
        if self.0 == StartupBoundary::PublishGeneration {
            return Err(StorageError::injected());
        }
        std::fs::rename(source, destination).map_err(StorageError::from)
    }

    fn replace_atomically(&self, source: &Path, destination: &Path) -> Result<(), StorageError> {
        if self.0 == StartupBoundary::PublishMarker {
            return Err(StorageError::injected());
        }
        std::fs::rename(source, destination).map_err(StorageError::from)
    }
}

#[tokio::test]
async fn first_run_publishes_a_verified_generation_before_its_marker() {
    let directory = tempdir().unwrap();
    let paths = paths(directory.path().join("data"));

    let runtime = reconcile_startup(&paths, &exhibition_note_lib::durable_fs::PlatformDurableFs)
        .await
        .unwrap();
    let marker = read_active_marker(&paths).unwrap();

    assert_eq!(marker.generation_id, runtime.generation.id);
    assert!(runtime.generation.database.is_file());
    assert!(runtime.generation.attachments.is_dir());
    assert!(paths.staging.read_dir().unwrap().next().is_none());

    runtime.database.close().await.unwrap();

    let restarted = reconcile_startup(&paths, &exhibition_note_lib::durable_fs::PlatformDurableFs)
        .await
        .unwrap();
    assert_eq!(restarted.generation.id, marker.generation_id);
    restarted.database.close().await.unwrap();
}

#[tokio::test]
async fn every_publication_boundary_failure_leaves_no_marker_to_an_incomplete_generation() {
    for boundary in [
        StartupBoundary::PublishGeneration,
        StartupBoundary::PublishMarker,
    ] {
        let directory = tempdir().unwrap();
        let paths = paths(directory.path().join("data"));

        assert!(
            reconcile_startup(&paths, &BoundaryFailure(boundary))
                .await
                .is_err()
        );
        assert!(!paths.active_marker.exists());
    }
}

#[tokio::test]
async fn failure_at_each_startup_boundary_never_publishes_an_incomplete_marker() {
    for boundary in [
        StartupBoundary::Discover,
        StartupBoundary::CreateStaging,
        StartupBoundary::CreateAttachments,
        StartupBoundary::InitializeDatabase,
        StartupBoundary::VerifyDatabase,
        StartupBoundary::PublishGeneration,
        StartupBoundary::PublishMarker,
        StartupBoundary::ReopenActive,
    ] {
        let directory = tempdir().unwrap();
        let paths = paths(directory.path().join("data"));

        assert!(
            reconcile_startup_with_hook(
                &paths,
                &exhibition_note_lib::durable_fs::PlatformDurableFs,
                |at| if at == boundary {
                    Err(StorageError::injected())
                } else {
                    Ok(())
                },
            )
            .await
            .is_err()
        );

        if let Ok(marker) = read_active_marker(&paths) {
            let generation = paths.generation(marker.generation_id);
            assert!(generation.database.is_file());
            assert!(generation.attachments.is_dir());
        }
    }
}

#[tokio::test]
async fn recovery_mode_rejects_runtime_access_before_any_write_connection() {
    let state = AppState::recovery_required(
        exhibition_note_lib::generation::startup::RecoveryReason::DataTracesWithoutMarker,
    );

    let access = state
        .ready()
        .await
        .err()
        .expect("recovery must reject access");
    assert_eq!(access.code, "recovery_required");
    assert!(matches!(
        *state.runtime.read().await,
        RuntimeMode::RecoveryRequired(_)
    ));
}
