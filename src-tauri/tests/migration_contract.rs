use exhibition_note_lib::db::{
    DatabaseVerificationPolicy, MigrationAuthorization, apply_pending_migrations, verify_database,
};
use rusqlite::Connection;
use sha2::{Digest, Sha256};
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

fn create_frozen_version_one_database(path: &Path) {
    let mut connection = open(path);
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
}

fn column_inventory(connection: &Connection, table: &str) -> Vec<String> {
    let mut statement = connection
        .prepare(&format!("PRAGMA table_info({table})"))
        .unwrap();
    statement
        .query_map([], |row| {
            Ok(format!(
                "{}|{}|{}|{}|{}|{}",
                row.get::<_, i64>(0)?,
                row.get::<_, String>(1)?,
                row.get::<_, String>(2)?,
                row.get::<_, i64>(3)?,
                row.get::<_, Option<String>>(4)?
                    .unwrap_or_else(|| "<null>".into()),
                row.get::<_, i64>(5)?,
            ))
        })
        .unwrap()
        .collect::<Result<Vec<_>, _>>()
        .unwrap()
}

fn index_inventory(connection: &Connection, table: &str) -> Vec<String> {
    let mut statement = connection
        .prepare(&format!("PRAGMA index_list({table})"))
        .unwrap();
    let mut indexes = statement
        .query_map([], |row| {
            Ok((
                row.get::<_, String>(1)?,
                row.get::<_, i64>(2)?,
                row.get::<_, String>(3)?,
                row.get::<_, i64>(4)?,
            ))
        })
        .unwrap()
        .collect::<Result<Vec<_>, _>>()
        .unwrap();
    indexes.sort_by(|left, right| left.0.cmp(&right.0));
    indexes
        .into_iter()
        .map(|(name, unique, origin, partial)| {
            let mut statement = connection
                .prepare(&format!("PRAGMA index_info(\"{name}\")"))
                .unwrap();
            let columns = statement
                .query_map([], |row| row.get::<_, String>(2))
                .unwrap()
                .collect::<Result<Vec<_>, _>>()
                .unwrap();
            format!("{name}|{unique}|{origin}|{partial}|{}", columns.join(","))
        })
        .collect()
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
fn frozen_initial_migration_has_the_checked_in_lf_sha256() {
    let bytes = include_bytes!("../migrations/0001_initial.sql");

    assert!(!bytes.windows(2).any(|pair| pair == b"\r\n"));
    assert_eq!(
        format!("{:x}", Sha256::digest(bytes)),
        "6193abe7d03f701fd54598c893b09b0df95bd33c656efee5ae8aaa27d7d39410"
    );
}

#[test]
fn fresh_database_has_exact_object_column_and_index_inventories() {
    let directory = tempdir().unwrap();
    let path = directory.path().join("database.sqlite3");
    create_frozen_version_one_database(&path);
    let connection = open(&path);

    let mut statement = connection
        .prepare(
            "SELECT type || '|' || name FROM sqlite_master \
             WHERE type IN ('table', 'index', 'view', 'trigger') ORDER BY type, name",
        )
        .unwrap();
    let objects = statement
        .query_map([], |row| row.get::<_, String>(0))
        .unwrap()
        .collect::<Result<Vec<_>, _>>()
        .unwrap();
    assert_eq!(
        objects,
        [
            "index|idx_attachments_exhibition",
            "index|idx_attachments_sha256",
            "index|idx_exhibitions_calendar",
            "index|idx_exhibitions_updated",
            "index|sqlite_autoindex_app_settings_1",
            "index|sqlite_autoindex_exhibition_attachments_1",
            "index|sqlite_autoindex_exhibition_attachments_2",
            "index|sqlite_autoindex_exhibitions_1",
            "table|app_settings",
            "table|exhibition_attachments",
            "table|exhibitions",
            "table|schema_migrations",
        ]
    );

    assert_eq!(
        column_inventory(&connection, "schema_migrations"),
        [
            "0|version|INTEGER|0|<null>|1",
            "1|name|TEXT|1|<null>|0",
            "2|checksum_sha256|TEXT|1|<null>|0",
            "3|app_version|TEXT|1|<null>|0",
            "4|pre_migration_backup_relpath|TEXT|0|<null>|0",
            "5|applied_at_ms|INTEGER|1|<null>|0",
        ]
    );
    assert_eq!(
        column_inventory(&connection, "app_settings"),
        [
            "0|key|TEXT|0|<null>|1",
            "1|value_json|TEXT|1|<null>|0",
            "2|updated_at_ms|INTEGER|1|<null>|0",
        ]
    );
    assert_eq!(
        column_inventory(&connection, "exhibitions"),
        [
            "0|id|TEXT|0|<null>|1",
            "1|name|TEXT|1|<null>|0",
            "2|date_kind|TEXT|1|<null>|0",
            "3|start_date|TEXT|0|<null>|0",
            "4|end_date_inclusive|TEXT|0|<null>|0",
            "5|time_zone|TEXT|1|<null>|0",
            "6|venue_name|TEXT|0|<null>|0",
            "7|address|TEXT|0|<null>|0",
            "8|opening_hours_text|TEXT|0|<null>|0",
            "9|ticket_price_text|TEXT|0|<null>|0",
            "10|original_text|TEXT|1|''|0",
            "11|source_url|TEXT|0|<null>|0",
            "12|notes|TEXT|0|<null>|0",
            "13|created_via|TEXT|1|<null>|0",
            "14|lifecycle_status|TEXT|1|<null>|0",
            "15|archived_at_ms|INTEGER|0|<null>|0",
            "16|extraction_model|TEXT|0|<null>|0",
            "17|extraction_schema_version|INTEGER|0|<null>|0",
            "18|confirmed_at_ms|INTEGER|1|<null>|0",
            "19|revision|INTEGER|1|<null>|0",
            "20|created_at_ms|INTEGER|1|<null>|0",
            "21|updated_at_ms|INTEGER|1|<null>|0",
        ]
    );
    assert_eq!(
        column_inventory(&connection, "exhibition_attachments"),
        [
            "0|id|TEXT|0|<null>|1",
            "1|exhibition_id|TEXT|1|<null>|0",
            "2|kind|TEXT|1|<null>|0",
            "3|relative_path|TEXT|1|<null>|0",
            "4|mime_type|TEXT|1|<null>|0",
            "5|width|INTEGER|1|<null>|0",
            "6|height|INTEGER|1|<null>|0",
            "7|file_size|INTEGER|1|<null>|0",
            "8|sha256|TEXT|1|<null>|0",
            "9|created_at_ms|INTEGER|1|<null>|0",
        ]
    );

    assert!(index_inventory(&connection, "schema_migrations").is_empty());
    assert_eq!(
        index_inventory(&connection, "app_settings"),
        ["sqlite_autoindex_app_settings_1|1|pk|0|key"]
    );
    assert_eq!(
        index_inventory(&connection, "exhibitions"),
        [
            "idx_exhibitions_calendar|0|c|0|archived_at_ms,lifecycle_status,start_date,end_date_inclusive",
            "idx_exhibitions_updated|0|c|0|updated_at_ms",
            "sqlite_autoindex_exhibitions_1|1|pk|0|id",
        ]
    );
    assert_eq!(
        index_inventory(&connection, "exhibition_attachments"),
        [
            "idx_attachments_exhibition|0|c|0|exhibition_id,created_at_ms",
            "idx_attachments_sha256|0|c|0|sha256",
            "sqlite_autoindex_exhibition_attachments_1|1|pk|0|id",
            "sqlite_autoindex_exhibition_attachments_2|1|u|0|relative_path",
        ]
    );
}

#[test]
fn read_only_verification_rejects_every_version_one_schema_drift_without_writes() {
    for mutation in [
        "DROP TABLE app_settings;",
        "DROP INDEX idx_exhibitions_updated;",
        "ALTER TABLE exhibitions ADD COLUMN unauthorized TEXT;",
        "CREATE TABLE extra_business(value TEXT);",
        "CREATE VIEW extra_view AS SELECT id FROM exhibitions;",
        "CREATE TRIGGER extra_trigger AFTER INSERT ON app_settings BEGIN SELECT 1; END;",
    ] {
        let directory = tempdir().unwrap();
        let path = directory.path().join("database.sqlite3");
        create_frozen_version_one_database(&path);
        let connection = open(&path);
        connection.execute_batch(mutation).unwrap();
        drop(connection);

        let before = snapshot(&path);
        let error = verify_database(&path, &DatabaseVerificationPolicy::current()).unwrap_err();
        assert_eq!(
            error.code(),
            "database_schema_drift",
            "mutation: {mutation}"
        );
        assert_eq!(snapshot(&path), before, "mutation: {mutation}");
    }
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
