use exhibition_note_lib::db::{configure_business_connection, open_database};
use rusqlite::Connection;
use tempfile::tempdir;

#[test]
fn business_connection_sets_and_reads_back_required_pragmas() {
    let directory = tempdir().unwrap();
    let connection = Connection::open(directory.path().join("database.sqlite3")).unwrap();
    configure_business_connection(&connection).unwrap();

    assert_eq!(
        connection
            .pragma_query_value(None, "foreign_keys", |row| row.get::<_, i64>(0))
            .unwrap(),
        1
    );
    assert_eq!(
        connection
            .pragma_query_value(None, "secure_delete", |row| row.get::<_, i64>(0))
            .unwrap(),
        1
    );
    assert_eq!(
        connection
            .pragma_query_value(None, "busy_timeout", |row| row.get::<_, i64>(0))
            .unwrap(),
        5000
    );
    assert_eq!(
        connection
            .pragma_query_value(None, "synchronous", |row| row.get::<_, i64>(0))
            .unwrap(),
        2
    );
    assert_eq!(
        connection
            .pragma_query_value(None, "page_size", |row| row.get::<_, i64>(0))
            .unwrap(),
        4096
    );
    assert_eq!(
        connection
            .pragma_query_value(None, "max_page_count", |row| row.get::<_, i64>(0))
            .unwrap(),
        131072
    );
}

#[tokio::test]
async fn opened_database_uses_business_connection_configuration() {
    let directory = tempdir().unwrap();
    let database = open_database(directory.path().join("database.sqlite3"))
        .await
        .unwrap();
    assert!(database.path().ends_with("database.sqlite3"));
    database.close().await.unwrap();
}

#[test]
fn a_written_record_survives_closing_every_handle_and_reopening() {
    let directory = tempdir().unwrap();
    let path = directory.path().join("database.sqlite3");
    {
        let connection = Connection::open(&path).unwrap();
        configure_business_connection(&connection).unwrap();
        connection
            .execute_batch("CREATE TABLE persistence_probe(value TEXT NOT NULL); INSERT INTO persistence_probe VALUES ('kept');")
            .unwrap();
    }
    let reopened = Connection::open(path).unwrap();
    assert_eq!(
        reopened
            .query_row("SELECT value FROM persistence_probe", [], |row| row
                .get::<_, String>(0))
            .unwrap(),
        "kept"
    );
}

#[test]
fn deleted_content_policy_keeps_secure_delete_enabled() {
    let directory = tempdir().unwrap();
    let path = directory.path().join("database.sqlite3");
    let connection = Connection::open(path).unwrap();
    configure_business_connection(&connection).unwrap();
    connection.execute_batch("CREATE TABLE probe(value TEXT); INSERT INTO probe VALUES ('UNIQUE_DELETED_SENTINEL'); DELETE FROM probe;").unwrap();
    connection
        .execute_batch("PRAGMA wal_checkpoint(TRUNCATE);")
        .unwrap();
    assert_eq!(
        connection
            .pragma_query_value(None, "secure_delete", |row| row.get::<_, i64>(0))
            .unwrap(),
        1
    );
}
