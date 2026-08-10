use crate::db::Database;
use std::path::PathBuf;

pub async fn create_vacuum_snapshot(database: &Database, destination: PathBuf) -> Result<(), ()> {
    database
        .connection
        .call(move |connection| -> rusqlite::Result<()> {
            connection.execute(
                "VACUUM INTO ?1",
                [destination.to_string_lossy().to_string()],
            )?;
            Ok(())
        })
        .await
        .map_err(|_| ())
}

pub async fn attachment_paths(database: &Database) -> Result<Vec<String>, ()> {
    database
        .connection
        .call(|connection| -> rusqlite::Result<Vec<String>> {
            let mut statement = connection.prepare(
                "SELECT relative_path FROM exhibition_attachments ORDER BY relative_path",
            )?;
            statement.query_map([], |row| row.get(0))?.collect()
        })
        .await
        .map_err(|_| ())
}

pub async fn schema_version(database: &Database) -> Result<i64, ()> {
    database
        .connection
        .call(|connection| connection.pragma_query_value(None, "user_version", |row| row.get(0)))
        .await
        .map_err(|_| ())
}
