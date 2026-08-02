use std::fmt;
use std::path::{Path, PathBuf};

use rusqlite::Connection as SqliteConnection;

pub const BUSY_TIMEOUT_MS: i64 = 5_000;
pub const MAX_PAGE_COUNT: i64 = 131_072;
pub const PAGE_SIZE: i64 = 4_096;

pub struct Database {
    path: PathBuf,
    pub(super) connection: tokio_rusqlite::Connection,
}

impl Database {
    pub fn path(&self) -> &Path {
        &self.path
    }

    pub async fn close(self) -> Result<(), DatabaseError> {
        self.connection
            .close()
            .await
            .map_err(|error| DatabaseError::Operation(error.to_string()))
    }
}

#[derive(Debug)]
pub enum DatabaseError {
    Io(std::io::Error),
    Sqlite(rusqlite::Error),
    Operation(String),
    FileTooLarge { actual: u64, maximum: u64 },
    IntegrityCheckFailed,
    ForeignKeyCheckFailed,
    SchemaDrift,
    BusinessPragmaMismatch,
    Migration(crate::db::MigrationError),
}

impl DatabaseError {
    pub fn code(&self) -> &'static str {
        match self {
            Self::FileTooLarge { .. } => "database_too_large",
            Self::IntegrityCheckFailed => "database_integrity_check_failed",
            Self::ForeignKeyCheckFailed => "database_foreign_key_check_failed",
            Self::SchemaDrift => "database_schema_drift",
            Self::BusinessPragmaMismatch => "database_pragma_mismatch",
            Self::Migration(error) => error.code(),
            Self::Io(_) | Self::Sqlite(_) | Self::Operation(_) => "database_open_failed",
        }
    }
}

impl fmt::Display for DatabaseError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(self.code())
    }
}

impl std::error::Error for DatabaseError {}

impl From<std::io::Error> for DatabaseError {
    fn from(error: std::io::Error) -> Self {
        Self::Io(error)
    }
}

impl From<rusqlite::Error> for DatabaseError {
    fn from(error: rusqlite::Error) -> Self {
        Self::Sqlite(error)
    }
}

impl From<crate::db::MigrationError> for DatabaseError {
    fn from(error: crate::db::MigrationError) -> Self {
        Self::Migration(error)
    }
}

pub async fn open_database(path: PathBuf) -> Result<Database, DatabaseError> {
    let connection = tokio_rusqlite::Connection::open(&path)
        .await
        .map_err(|error| DatabaseError::Operation(error.to_string()))?;
    connection
        .call(|connection| {
            configure_business_connection(connection)
                .map_err(|error| rusqlite::Error::ToSqlConversionFailure(Box::new(error)))
        })
        .await
        .map_err(|error| DatabaseError::Operation(error.to_string()))?;
    Ok(Database { path, connection })
}

pub fn configure_business_connection(connection: &SqliteConnection) -> Result<(), DatabaseError> {
    connection.pragma_update(None, "foreign_keys", 1)?;
    connection.pragma_update(None, "secure_delete", 1)?;
    connection.busy_timeout(std::time::Duration::from_millis(BUSY_TIMEOUT_MS as u64))?;
    connection.pragma_update(None, "journal_mode", "WAL")?;
    connection.pragma_update(None, "synchronous", "FULL")?;
    connection.pragma_update(None, "page_size", PAGE_SIZE)?;
    connection.pragma_update(None, "max_page_count", MAX_PAGE_COUNT)?;
    verify_business_pragmas(connection)
}

pub(crate) fn verify_business_pragmas(connection: &SqliteConnection) -> Result<(), DatabaseError> {
    let foreign_keys: i64 =
        connection.pragma_query_value(None, "foreign_keys", |row| row.get(0))?;
    let secure_delete: i64 =
        connection.pragma_query_value(None, "secure_delete", |row| row.get(0))?;
    let busy_timeout: i64 =
        connection.pragma_query_value(None, "busy_timeout", |row| row.get(0))?;
    let journal_mode: String =
        connection.pragma_query_value(None, "journal_mode", |row| row.get(0))?;
    let synchronous: i64 = connection.pragma_query_value(None, "synchronous", |row| row.get(0))?;
    let page_size: i64 = connection.pragma_query_value(None, "page_size", |row| row.get(0))?;
    let max_page_count: i64 =
        connection.pragma_query_value(None, "max_page_count", |row| row.get(0))?;
    if (
        foreign_keys,
        secure_delete,
        busy_timeout,
        journal_mode.to_ascii_lowercase(),
        synchronous,
        page_size,
        max_page_count,
    ) == (
        1,
        1,
        BUSY_TIMEOUT_MS,
        "wal".into(),
        2,
        PAGE_SIZE,
        MAX_PAGE_COUNT,
    ) {
        Ok(())
    } else {
        Err(DatabaseError::BusinessPragmaMismatch)
    }
}
