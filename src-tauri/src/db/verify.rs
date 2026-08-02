use std::path::Path;

use rusqlite::{Connection, OptionalExtension};

use super::connection::{DatabaseError, configure_business_connection, verify_business_pragmas};
use super::migrations::{current_schema_version, validate_database_migration_chain};

pub const DEFAULT_MAXIMUM_BYTES: u64 = 512 * 1024 * 1024;
pub const CURRENT_SCHEMA_VERSION: i64 = 1;

#[derive(Debug, Clone, Copy)]
pub struct DatabaseVerificationPolicy {
    pub maximum_schema_version: i64,
    pub maximum_bytes: u64,
    pub require_business_pragmas: bool,
}

impl DatabaseVerificationPolicy {
    pub const fn current() -> Self {
        Self {
            maximum_schema_version: CURRENT_SCHEMA_VERSION,
            maximum_bytes: DEFAULT_MAXIMUM_BYTES,
            require_business_pragmas: true,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VerifiedDatabase {
    pub schema_version: i64,
    pub migration_count: usize,
    pub bytes: u64,
}

pub fn verify_database(
    path: &Path,
    policy: &DatabaseVerificationPolicy,
) -> Result<VerifiedDatabase, DatabaseError> {
    let bytes = std::fs::metadata(path)?.len();
    if bytes > policy.maximum_bytes {
        return Err(DatabaseError::FileTooLarge {
            actual: bytes,
            maximum: policy.maximum_bytes,
        });
    }
    let connection = Connection::open(path)?;
    if policy.require_business_pragmas {
        configure_business_connection(&connection)?;
        verify_business_pragmas(&connection)?;
    }
    let integrity: String =
        connection.pragma_query_value(None, "integrity_check", |row| row.get(0))?;
    if integrity != "ok" {
        return Err(DatabaseError::IntegrityCheckFailed);
    }
    let foreign_key_problem: Option<i64> = connection
        .query_row("PRAGMA foreign_key_check", [], |row| row.get(0))
        .optional()?;
    if foreign_key_problem.is_some() {
        return Err(DatabaseError::ForeignKeyCheckFailed);
    }
    let migration_count =
        validate_database_migration_chain(&connection, policy.maximum_schema_version)?;
    let schema_version = current_schema_version(&connection)?;
    Ok(VerifiedDatabase {
        schema_version,
        migration_count,
        bytes,
    })
}
