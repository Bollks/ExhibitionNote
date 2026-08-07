use exhibition_note_lib::artifact::archive::{
    ArtifactError, build_store_archive, validate_archive,
};
use exhibition_note_lib::artifact::manifest::{
    ArtifactKind, ArtifactManifestV1, BackupKind, ManifestEntryV1,
};
use sha2::{Digest, Sha256};
use tempfile::tempdir;

fn manifest(path: &str, bytes: &[u8]) -> ArtifactManifestV1 {
    ArtifactManifestV1 {
        format_version: 1,
        artifact_kind: ArtifactKind::Backup,
        app_version: "0.1.0".into(),
        database_schema_version: 1,
        created_at_ms: 1,
        backup_kind: Some(BackupKind::Manual),
        entries: vec![ManifestEntryV1 {
            relative_path: path.into(),
            byte_length: bytes.len() as u64,
            sha256: format!("{:x}", Sha256::digest(bytes)),
        }],
    }
}

#[test]
fn accepts_only_a_strict_stored_manifest_and_allowlisted_payload() {
    let directory = tempdir().unwrap();
    let database = directory.path().join("database.sqlite3");
    std::fs::write(&database, b"sqlite snapshot").unwrap();
    let archive = directory.path().join("backup.zip");
    build_store_archive(
        &manifest("database.sqlite3", b"sqlite snapshot"),
        &[("database.sqlite3".into(), database)],
        &archive,
    )
    .unwrap();
    assert_eq!(
        validate_archive(&archive, ArtifactKind::Backup)
            .unwrap()
            .backup_kind,
        Some(BackupKind::Manual)
    );
    assert_eq!(
        validate_archive(&archive, ArtifactKind::PortableExport),
        Err(ArtifactError::Invalid)
    );
}

#[test]
fn rejects_traversal_and_manifest_hash_mismatch() {
    let directory = tempdir().unwrap();
    let source = directory.path().join("source");
    std::fs::write(&source, b"payload").unwrap();
    assert_eq!(
        build_store_archive(
            &manifest("../database.sqlite3", b"payload"),
            &[("../database.sqlite3".into(), source.clone())],
            &directory.path().join("bad.zip"),
        ),
        Err(ArtifactError::Invalid)
    );
    let archive = directory.path().join("hash.zip");
    build_store_archive(
        &manifest("database.sqlite3", b"different"),
        &[("database.sqlite3".into(), source)],
        &archive,
    )
    .unwrap();
    assert_eq!(
        validate_archive(&archive, ArtifactKind::Backup),
        Err(ArtifactError::Invalid)
    );
}
