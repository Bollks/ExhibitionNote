use exhibition_note_lib::db::{
    DatabaseVerificationPolicy, MigrationAuthorization, apply_pending_migrations, verify_database,
};
use rusqlite::Connection;
use tempfile::tempdir;

fn open(path: &std::path::Path) -> Connection {
    Connection::open(path).unwrap()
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
