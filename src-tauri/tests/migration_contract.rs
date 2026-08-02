use exhibition_note_lib::db::{
    DatabaseVerificationPolicy, MigrationAuthorization, apply_pending_migrations, verify_database,
};
use rusqlite::Connection;
use std::path::{Path, PathBuf};
use std::time::SystemTime;
use tempfile::tempdir;

fn open(path: &std::path::Path) -> Connection {
    Connection::open(path).unwrap()
}

#[derive(Debug, PartialEq, Eq)]
struct DatabaseSnapshot {
    bytes: Vec<u8>,
    modified: SystemTime,
    wal_exists: bool,
    shm_exists: bool,
}

fn snapshot(path: &Path) -> DatabaseSnapshot {
    let metadata = std::fs::metadata(path).unwrap();
    DatabaseSnapshot {
        bytes: std::fs::read(path).unwrap(),
        modified: metadata.modified().unwrap(),
        wal_exists: sidecar(path, "-wal").exists(),
        shm_exists: sidecar(path, "-shm").exists(),
    }
}

fn sidecar(path: &Path, suffix: &str) -> PathBuf {
    PathBuf::from(format!("{}{}", path.display(), suffix))
}

#[test]
fn fresh_database_gets_exact_schema_and_is_idempotent() {
    let directory = tempdir().unwrap();
    let path = directory.path().join("database.sqlite3");
    let mut connection = open(&path);
    let applied = apply_pending_migrations(
        &mut connection,
        "0.1.0",
        MigrationAuthorization::FreshDatabase,
        42,
    )
    .unwrap();
    assert_eq!(applied.len(), 1);
    assert_eq!(
        connection
            .pragma_query_value(None, "user_version", |row| row.get::<_, i64>(0))
            .unwrap(),
        1
    );
    assert_eq!(
        connection
            .query_row("SELECT count(*) FROM schema_migrations", [], |row| row
                .get::<_, i64>(0))
            .unwrap(),
        1
    );
    assert!(connection.prepare("SELECT * FROM exhibitions").is_ok());
    assert!(
        connection
            .prepare("SELECT * FROM exhibition_attachments")
            .is_ok()
    );
    assert!(
        apply_pending_migrations(
            &mut connection,
            "0.1.0",
            MigrationAuthorization::FreshDatabase,
            43
        )
        .unwrap()
        .is_empty()
    );
}

#[test]
fn non_fresh_pending_database_requires_backup_even_with_fresh_authorization() {
    let directory = tempdir().unwrap();
    let mut connection = open(&directory.path().join("database.sqlite3"));
    connection
        .execute_batch("CREATE TABLE unrelated_state(value TEXT);")
        .unwrap();
    let error = apply_pending_migrations(
        &mut connection,
        "0.1.0",
        MigrationAuthorization::FreshDatabase,
        42,
    )
    .unwrap_err();
    assert_eq!(error.code(), "migration_backup_required");
    assert!(
        connection
            .prepare("SELECT * FROM schema_migrations")
            .is_err()
    );
}

#[test]
fn non_first_empty_file_pending_migration_requires_backup() {
    let directory = tempdir().unwrap();
    let path = directory.path().join("database.sqlite3");
    let mut connection = open(&path);
    connection.pragma_update(None, "user_version", 1).unwrap();

    let error = apply_pending_migrations(
        &mut connection,
        "0.1.0",
        MigrationAuthorization::FreshDatabase,
        42,
    )
    .unwrap_err();

    assert_eq!(error.code(), "migration_backup_required");
    assert!(
        connection
            .prepare("SELECT * FROM schema_migrations")
            .is_err()
    );
}

#[test]
fn checksum_and_user_version_anomalies_are_rejected_without_writes() {
    let directory = tempdir().unwrap();
    let path = directory.path().join("database.sqlite3");
    let mut connection = open(&path);
    apply_pending_migrations(
        &mut connection,
        "0.1.0",
        MigrationAuthorization::FreshDatabase,
        42,
    )
    .unwrap();
    let original_checksum: String = connection
        .query_row("SELECT checksum_sha256 FROM schema_migrations", [], |row| {
            row.get(0)
        })
        .unwrap();
    connection.execute("UPDATE schema_migrations SET checksum_sha256 = '0000000000000000000000000000000000000000000000000000000000000000'", []).unwrap();
    let error = apply_pending_migrations(
        &mut connection,
        "0.1.0",
        MigrationAuthorization::FreshDatabase,
        43,
    )
    .unwrap_err();
    assert_eq!(error.code(), "migration_checksum_mismatch");
    connection
        .execute(
            "UPDATE schema_migrations SET checksum_sha256 = ?1",
            [&original_checksum],
        )
        .unwrap();
    connection.pragma_update(None, "user_version", 0).unwrap();
    let error = apply_pending_migrations(
        &mut connection,
        "0.1.0",
        MigrationAuthorization::FreshDatabase,
        44,
    )
    .unwrap_err();
    assert_eq!(error.code(), "migration_user_version_mismatch");
}

#[test]
fn checksum_mismatch_wins_over_user_version_mismatch_but_not_schema_newer() {
    let directory = tempdir().unwrap();
    let path = directory.path().join("database.sqlite3");
    let mut connection = open(&path);
    apply_pending_migrations(
        &mut connection,
        "0.1.0",
        MigrationAuthorization::FreshDatabase,
        42,
    )
    .unwrap();
    connection
        .execute(
            "UPDATE schema_migrations SET checksum_sha256 = ?1",
            ["0".repeat(64)],
        )
        .unwrap();
    connection.pragma_update(None, "user_version", 0).unwrap();

    let error = apply_pending_migrations(
        &mut connection,
        "0.1.0",
        MigrationAuthorization::FreshDatabase,
        43,
    )
    .unwrap_err();
    assert_eq!(error.code(), "migration_checksum_mismatch");

    connection.pragma_update(None, "user_version", 2).unwrap();
    let error = apply_pending_migrations(
        &mut connection,
        "0.1.0",
        MigrationAuthorization::FreshDatabase,
        44,
    )
    .unwrap_err();
    assert_eq!(error.code(), "migration_schema_too_new");
}

#[test]
fn verification_checks_integrity_foreign_keys_and_schema_version() {
    let directory = tempdir().unwrap();
    let path = directory.path().join("database.sqlite3");
    let mut connection = open(&path);
    apply_pending_migrations(
        &mut connection,
        "0.1.0",
        MigrationAuthorization::FreshDatabase,
        42,
    )
    .unwrap();
    drop(connection);
    let verified = verify_database(&path, &DatabaseVerificationPolicy::current()).unwrap();
    assert_eq!(verified.schema_version, 1);
    assert_eq!(verified.migration_count, 1);
}

#[test]
fn newer_schema_is_rejected_without_reinitializing_the_database() {
    let directory = tempdir().unwrap();
    let path = directory.path().join("database.sqlite3");
    let mut connection = open(&path);
    apply_pending_migrations(
        &mut connection,
        "0.1.0",
        MigrationAuthorization::FreshDatabase,
        42,
    )
    .unwrap();
    connection.pragma_update(None, "user_version", 2).unwrap();
    let error = apply_pending_migrations(
        &mut connection,
        "0.1.0",
        MigrationAuthorization::FreshDatabase,
        43,
    )
    .unwrap_err();
    assert_eq!(error.code(), "migration_schema_too_new");
    assert!(connection.prepare("SELECT * FROM exhibitions").is_ok());
}

#[test]
fn verification_keeps_checksum_mismatch_file_and_sidecars_unchanged() {
    let directory = tempdir().unwrap();
    let path = directory.path().join("database.sqlite3");
    let mut connection = open(&path);
    apply_pending_migrations(
        &mut connection,
        "0.1.0",
        MigrationAuthorization::FreshDatabase,
        42,
    )
    .unwrap();
    connection
        .pragma_update(None, "journal_mode", "DELETE")
        .unwrap();
    connection
        .execute(
            "UPDATE schema_migrations SET checksum_sha256 = ?1",
            ["0".repeat(64)],
        )
        .unwrap();
    drop(connection);

    let before = snapshot(&path);
    let error = verify_database(&path, &DatabaseVerificationPolicy::current()).unwrap_err();
    assert_eq!(error.code(), "migration_checksum_mismatch");
    assert_eq!(snapshot(&path), before);
}

#[test]
fn verification_keeps_newer_schema_file_and_sidecars_unchanged() {
    let directory = tempdir().unwrap();
    let path = directory.path().join("database.sqlite3");
    let mut connection = open(&path);
    apply_pending_migrations(
        &mut connection,
        "0.1.0",
        MigrationAuthorization::FreshDatabase,
        42,
    )
    .unwrap();
    connection
        .pragma_update(None, "journal_mode", "DELETE")
        .unwrap();
    connection.pragma_update(None, "user_version", 2).unwrap();
    drop(connection);

    let before = snapshot(&path);
    let error = verify_database(&path, &DatabaseVerificationPolicy::current()).unwrap_err();
    assert_eq!(error.code(), "migration_schema_too_new");
    assert_eq!(snapshot(&path), before);
}

#[test]
fn verification_reports_a_real_foreign_key_violation_with_its_dedicated_code() {
    let directory = tempdir().unwrap();
    let path = directory.path().join("database.sqlite3");
    let mut connection = open(&path);
    apply_pending_migrations(
        &mut connection,
        "0.1.0",
        MigrationAuthorization::FreshDatabase,
        42,
    )
    .unwrap();
    connection.pragma_update(None, "foreign_keys", 0).unwrap();
    connection
        .execute(
            "INSERT INTO exhibition_attachments (id, exhibition_id, kind, relative_path, mime_type, width, height, file_size, sha256, created_at_ms) VALUES ('attachment', 'missing', 'source_image', 'attachments/source.webp', 'image/webp', 1, 1, 0, ?1, 42)",
            ["a".repeat(64)],
        )
        .unwrap();
    drop(connection);

    let error = verify_database(&path, &DatabaseVerificationPolicy::current()).unwrap_err();
    assert_eq!(error.code(), "database_foreign_key_check_failed");
}
