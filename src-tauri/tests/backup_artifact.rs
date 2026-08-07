#![allow(dead_code, unused_imports)]

#[path = "../src/app_paths.rs"]
mod app_paths;
#[path = "../src/artifact/mod.rs"]
mod artifact;
#[path = "../src/clock.rs"]
mod clock;
#[path = "../src/db/mod.rs"]
mod db;
#[path = "../src/domain/mod.rs"]
mod domain;
#[path = "../src/durable_fs.rs"]
mod durable_fs;
#[path = "../src/generation/mod.rs"]
mod generation;
#[path = "../src/services/mod.rs"]
mod services;
#[path = "../src/state.rs"]
mod state;
#[path = "../src/transfer/mod.rs"]
mod transfer;
#[path = "../src/write_gate.rs"]
mod write_gate;

use app_paths::AppPaths;
use artifact::archive::{extract_verified_archive, validate_archive};
use artifact::manifest::{ArtifactKind, BackupKind};
use durable_fs::PlatformDurableFs;
use generation::startup::reconcile_startup;
use tempfile::tempdir;

#[tokio::test]
async fn manual_backup_is_a_verified_vacuum_snapshot_without_wal_payloads() {
    let directory = tempdir().unwrap();
    let paths = AppPaths::from_test_root(directory.path().join("data"));
    let runtime = reconcile_startup(&paths, &PlatformDurableFs).await.unwrap();
    let summary = services::backup::create_backup(&runtime, BackupKind::Manual)
        .await
        .unwrap();
    let backup = paths.backups().join(&summary.file_name);
    let manifest = validate_archive(&backup, ArtifactKind::Backup).unwrap();
    assert!(
        manifest
            .entries
            .iter()
            .any(|entry| entry.relative_path == "database.sqlite3")
    );
    assert!(!manifest.entries.iter().any(
        |entry| entry.relative_path.ends_with("-wal") || entry.relative_path.ends_with("-shm")
    ));
    let extracted = directory.path().join("extracted");
    extract_verified_archive(&backup, ArtifactKind::Backup, &extracted).unwrap();
    db::verify_database(
        &extracted.join("database.sqlite3"),
        &db::DatabaseVerificationPolicy::current(),
    )
    .unwrap();
}

#[tokio::test]
async fn lists_verifies_and_deletes_only_a_named_valid_backup() {
    let directory = tempdir().unwrap();
    let paths = AppPaths::from_test_root(directory.path().join("data"));
    let runtime = reconcile_startup(&paths, &PlatformDurableFs).await.unwrap();
    let summary = services::backup::create_backup(&runtime, BackupKind::Manual)
        .await
        .unwrap();
    assert_eq!(services::backup::list_backups(&runtime).unwrap().len(), 1);
    services::backup::verify_named_backup(&runtime, &summary.file_name).unwrap();
    assert!(services::backup::delete_named_backup(&runtime, "../outside.zip").is_err());
    services::backup::delete_named_backup(&runtime, &summary.file_name).unwrap();
    assert!(services::backup::list_backups(&runtime).unwrap().is_empty());
}

#[tokio::test]
async fn restore_publishes_a_verified_new_generation_and_keeps_a_safety_backup() {
    let directory = tempdir().unwrap();
    let paths = AppPaths::from_test_root(directory.path().join("data"));
    let runtime = reconcile_startup(&paths, &PlatformDurableFs).await.unwrap();
    let old_generation = runtime.generation.id;
    let source = services::backup::create_backup(&runtime, BackupKind::Manual)
        .await
        .unwrap();
    let result = services::restore::restore_backup(&runtime, &source.file_name)
        .await
        .unwrap();
    assert!(result.restart_required);
    let discovered = generation::startup::discover(&paths);
    let generation::startup::GenerationDiscovery::Active(active) = discovered else {
        panic!("restored generation must be active");
    };
    assert_ne!(active.id, old_generation);
    db::verify_database(&active.database, &db::DatabaseVerificationPolicy::current()).unwrap();
    assert!(
        services::backup::list_backups(&runtime)
            .unwrap()
            .iter()
            .any(|item| item.kind == BackupKind::PreRestore)
    );
    assert!(!paths.restore_journal().exists());
}
