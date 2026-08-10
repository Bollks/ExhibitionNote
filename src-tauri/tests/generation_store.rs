#![allow(dead_code, unused_imports)] // This harness compiles the same source modules with their test-only constructor.
#[path = "../src/artifact/mod.rs"]
mod artifact;
#[path = "../src/clock.rs"]
mod clock;
#[path = "../src/services/mod.rs"]
mod services;
#[path = "../src/transfer/mod.rs"]
mod transfer;

#[path = "../src/app_paths.rs"]
mod app_paths;
#[path = "../src/db/mod.rs"]
mod db;
#[path = "../src/domain/mod.rs"]
mod domain;
#[path = "../src/durable_fs.rs"]
mod durable_fs;
#[path = "../src/generation/mod.rs"]
mod generation;
#[path = "../src/state.rs"]
mod state;
#[path = "../src/write_gate.rs"]
mod write_gate;

use app_paths::AppPaths;
use durable_fs::{DurableFs, PlatformDurableFs, StorageError};
use generation::marker::{
    ActiveGenerationMarkerV1, MarkerWriteStage, read_active_marker, write_active_marker_with_hook,
};
use generation::startup::{GenerationDiscovery, discover};
use std::fs::{self, File};
use std::path::{Path, PathBuf};
use uuid::Uuid;

struct Fixture {
    root: PathBuf,
    paths: AppPaths,
    original_generation_count: usize,
}

impl Fixture {
    fn empty() -> Self {
        let root = std::env::temp_dir().join(format!(
            "exhibition-note-generation-test-{}",
            Uuid::now_v7()
        ));
        let paths = AppPaths::from_test_root(root.clone());
        Self {
            root,
            paths,
            original_generation_count: 0,
        }
    }

    fn with_trace(trace: &str) -> Self {
        let fixture = Self::empty();
        match trace {
            "generation" => {
                let generation = fixture.paths.generation(Uuid::now_v7());
                fs::create_dir_all(generation.attachments).unwrap();
                File::create(generation.database).unwrap();
            }
            "backup" => {
                fs::create_dir_all(fixture.paths.backups()).unwrap();
                File::create(fixture.paths.backups().join("backup.sqlite3")).unwrap();
            }
            "legacy_database" => {
                fs::create_dir_all(&fixture.root).unwrap();
                File::create(fixture.root.join("exhibition-note.sqlite3")).unwrap();
            }
            "restore_journal" => {
                fs::create_dir_all(fixture.paths.store()).unwrap();
                File::create(fixture.paths.restore_journal()).unwrap();
            }
            _ => unreachable!(),
        }
        let original_generation_count = fixture.generation_count();
        Self {
            original_generation_count,
            ..fixture
        }
    }

    fn with_valid_marker() -> (Self, Uuid) {
        let fixture = Self::empty();
        let id = Uuid::parse_str("018f89f0-8904-7cc5-b824-2f540120f25f").unwrap();
        let generation = fixture.paths.generation(id);
        fs::create_dir_all(&generation.attachments).unwrap();
        File::create(&generation.database).unwrap();
        fs::create_dir_all(fixture.paths.store()).unwrap();
        fs::write(
            fixture.paths.active_marker(),
            include_bytes!("../../contracts/fixtures/storage/active-generation-v1.json"),
        )
        .unwrap();
        (fixture, id)
    }

    fn discover(&self) -> GenerationDiscovery {
        discover(&self.paths)
    }

    fn generation_count(&self) -> usize {
        fs::read_dir(self.paths.generations())
            .map(|entries| entries.count())
            .unwrap_or(0)
    }

    fn original_generation_count(&self) -> usize {
        self.original_generation_count
    }
}

#[test]
fn creates_nothing_when_marker_is_missing_but_data_traces_exist() {
    for trace in ["generation", "backup", "legacy_database", "restore_journal"] {
        let fixture = Fixture::with_trace(trace);
        assert!(matches!(
            fixture.discover(),
            GenerationDiscovery::RecoveryRequired(_)
        ));
        assert_eq!(
            fixture.generation_count(),
            fixture.original_generation_count()
        );
    }
}

#[test]
fn empty_root_is_first_run_and_does_not_create_the_layout() {
    let fixture = Fixture::empty();
    assert!(matches!(fixture.discover(), GenerationDiscovery::FirstRun));
    assert!(!fixture.root.exists());
}

#[test]
fn accepts_a_valid_strict_snake_case_marker_and_direct_uuid_generation() {
    let (fixture, id) = Fixture::with_valid_marker();
    let GenerationDiscovery::Active(layout) = fixture.discover() else {
        panic!("valid marker should be active")
    };
    assert_eq!(layout.id, id);
    assert_eq!(
        layout.root,
        fixture.paths.generations().join(id.to_string())
    );
    assert_eq!(layout.database, layout.root.join("exhibition-note.sqlite3"));
    assert_eq!(layout.attachments, layout.root.join("attachments"));
    assert_eq!(
        include_bytes!("../../contracts/fixtures/storage/active-generation-v1.json"),
        b"{\n  \"format_version\": 1,\n  \"generation_id\": \"018f89f0-8904-7cc5-b824-2f540120f25f\"\n}\n"
    );
}

#[test]
fn valid_marker_with_restore_journal_requires_recovery() {
    let (fixture, _) = Fixture::with_valid_marker();
    fs::write(fixture.paths.restore_journal(), b"{\"format_version\":1}").unwrap();

    assert!(matches!(
        fixture.discover(),
        GenerationDiscovery::RecoveryRequired(_)
    ));
}

#[test]
fn valid_marker_with_malformed_restore_journal_requires_recovery() {
    let (fixture, _) = Fixture::with_valid_marker();
    fs::write(fixture.paths.restore_journal(), b"not-json").unwrap();

    assert!(matches!(
        fixture.discover(),
        GenerationDiscovery::RecoveryRequired(_)
    ));
}

#[test]
fn marker_and_restore_journal_generation_disagreement_requires_recovery() {
    let (fixture, _) = Fixture::with_valid_marker();
    fs::write(
        fixture.paths.restore_journal(),
        b"{\"format_version\":1,\"generation_id\":\"018f89f0-8904-7cc5-b824-2f540120f260\"}",
    )
    .unwrap();

    assert!(matches!(
        fixture.discover(),
        GenerationDiscovery::RecoveryRequired(_)
    ));
}

#[test]
fn rejects_invalid_or_ambiguous_marker_states() {
    for bytes in [
        b"{\"format_version\":1,\"generation_id\":\"not-a-uuid\"}".as_slice(),
        b"{\"format_version\":2,\"generation_id\":\"018f89f0-8904-7cc5-b824-2f540120f25f\"}".as_slice(),
        b"{\"format_version\":1,\"generation_id\":\"018f89f0-8904-7cc5-b824-2f540120f25f\",\"extra\":true}".as_slice(),
    ] {
        let fixture = Fixture::empty();
        fs::create_dir_all(fixture.paths.store()).unwrap();
        fs::write(fixture.paths.active_marker(), bytes).unwrap();
        assert!(matches!(fixture.discover(), GenerationDiscovery::RecoveryRequired(_)));
    }

    let fixture = Fixture::empty();
    fs::create_dir_all(fixture.paths.store()).unwrap();
    fs::write(
        fixture.paths.active_marker(),
        include_bytes!("../../contracts/fixtures/storage/active-generation-v1.json"),
    )
    .unwrap();
    assert!(matches!(
        fixture.discover(),
        GenerationDiscovery::RecoveryRequired(_)
    ));
}

#[cfg(windows)]
#[test]
fn rejects_reparse_point_database_and_attachments_children() {
    use std::os::windows::fs::{symlink_dir, symlink_file};

    let (database_fixture, database_id) = Fixture::with_valid_marker();
    let database = database_fixture.paths.generation(database_id).database;
    let database_target = database_fixture.root.join("outside-database.sqlite3");
    fs::write(&database_target, b"outside").unwrap();
    fs::remove_file(&database).unwrap();
    if symlink_file(&database_target, &database).is_ok() {
        assert!(matches!(
            database_fixture.discover(),
            GenerationDiscovery::RecoveryRequired(_)
        ));
    }

    let (attachments_fixture, attachments_id) = Fixture::with_valid_marker();
    let attachments = attachments_fixture
        .paths
        .generation(attachments_id)
        .attachments;
    let attachments_target = attachments_fixture.root.join("outside-attachments");
    fs::create_dir(&attachments_target).unwrap();
    fs::remove_dir(&attachments).unwrap();
    if symlink_dir(&attachments_target, &attachments).is_ok() {
        assert!(matches!(
            attachments_fixture.discover(),
            GenerationDiscovery::RecoveryRequired(_)
        ));
    }
}

#[test]
fn publish_new_never_replaces_an_existing_destination() {
    let fixture = Fixture::empty();
    fs::create_dir_all(&fixture.root).unwrap();
    let source = fixture.root.join("source");
    let destination = fixture.root.join("destination");
    fs::write(&source, b"new").unwrap();
    fs::write(&destination, b"old").unwrap();

    assert!(
        PlatformDurableFs
            .publish_new(&source, &destination)
            .is_err()
    );
    assert_eq!(fs::read(&destination).unwrap(), b"old");
    assert_eq!(fs::read(&source).unwrap(), b"new");
}

#[cfg(any(target_os = "linux", target_os = "macos"))]
#[test]
fn publish_new_atomically_publishes_to_an_absent_destination() {
    let fixture = Fixture::empty();
    fs::create_dir_all(&fixture.root).unwrap();
    let source = fixture.root.join("source-absent");
    let destination = fixture.root.join("destination-absent");
    fs::write(&source, b"new").unwrap();

    PlatformDurableFs
        .publish_new(&source, &destination)
        .expect("supported platform must atomically publish an absent destination");
    assert!(!source.exists());
    assert_eq!(fs::read(&destination).unwrap(), b"new");
}

#[derive(Clone, Copy)]
enum FailurePoint {
    Write,
    Flush,
    ReopenVerify,
    AtomicReplace,
}

struct FakeDurableFs {
    failure: FailurePoint,
}

impl DurableFs for FakeDurableFs {
    fn flush_file(&self, _file: &File) -> Result<(), StorageError> {
        match self.failure {
            FailurePoint::Flush => Err(StorageError::injected()),
            _ => Ok(()),
        }
    }
    fn publish_new(&self, _source: &Path, _destination: &Path) -> Result<(), StorageError> {
        Ok(())
    }
    fn replace_atomically(&self, _source: &Path, _destination: &Path) -> Result<(), StorageError> {
        match self.failure {
            FailurePoint::AtomicReplace => Err(StorageError::injected()),
            _ => Ok(()),
        }
    }
}

fn assert_old_marker_survives(failure: FailurePoint) {
    let (fixture, old_id) = Fixture::with_valid_marker();
    let fs = FakeDurableFs { failure };
    let next = ActiveGenerationMarkerV1 {
        format_version: 1,
        generation_id: Uuid::now_v7(),
    };
    let result = write_active_marker_with_hook(&fixture.paths, &fs, &next, |stage| {
        if matches!(
            (failure, stage),
            (FailurePoint::Write, MarkerWriteStage::Write)
                | (FailurePoint::ReopenVerify, MarkerWriteStage::ReopenVerify)
        ) {
            Err(StorageError::injected())
        } else {
            Ok(())
        }
    });
    assert!(result.is_err());
    assert_eq!(
        read_active_marker(&fixture.paths).unwrap().generation_id,
        old_id
    );
}

#[test]
fn atomic_marker_failures_leave_old_marker_readable() {
    for failure in [
        FailurePoint::Write,
        FailurePoint::Flush,
        FailurePoint::ReopenVerify,
        FailurePoint::AtomicReplace,
    ] {
        assert_old_marker_survives(failure);
    }
}
