use std::fmt;

use rusqlite::{Connection, OptionalExtension, TransactionBehavior, params};
use sha2::{Digest, Sha256};

use super::connection::configure_business_connection;

const INITIAL_SQL: &[u8] = include_bytes!("../../migrations/0001_initial.sql");

#[derive(Clone, Copy)]
struct Migration {
    version: i64,
    name: &'static str,
    sql: &'static [u8],
}

const MIGRATIONS: &[Migration] = &[Migration {
    version: 1,
    name: "initial",
    sql: INITIAL_SQL,
}];

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AppliedMigration {
    pub version: i64,
    pub name: String,
    pub checksum_sha256: String,
}

pub enum MigrationAuthorization {
    FreshDatabase,
}

#[derive(Debug)]
pub enum MigrationError {
    BackupRequired,
    ChecksumMismatch,
    UserVersionMismatch,
    SchemaTooNew,
    InvalidMigrationSql,
    Sqlite(rusqlite::Error),
}

impl MigrationError {
    pub fn code(&self) -> &'static str {
        match self {
            Self::BackupRequired => "migration_backup_required",
            Self::ChecksumMismatch => "migration_checksum_mismatch",
            Self::UserVersionMismatch => "migration_user_version_mismatch",
            Self::SchemaTooNew => "migration_schema_too_new",
            Self::InvalidMigrationSql | Self::Sqlite(_) => "migration_failed",
        }
    }
}

impl fmt::Display for MigrationError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(self.code())
    }
}

impl std::error::Error for MigrationError {}

impl From<rusqlite::Error> for MigrationError {
    fn from(error: rusqlite::Error) -> Self {
        Self::Sqlite(error)
    }
}

pub fn apply_pending_migrations(
    connection: &mut Connection,
    app_version: &str,
    authorization: MigrationAuthorization,
    now_ms: i64,
) -> Result<Vec<AppliedMigration>, MigrationError> {
    apply_registry(connection, app_version, authorization, now_ms, MIGRATIONS)
}

fn apply_registry(
    connection: &mut Connection,
    app_version: &str,
    _authorization: MigrationAuthorization,
    now_ms: i64,
    migrations: &[Migration],
) -> Result<Vec<AppliedMigration>, MigrationError> {
    let current_user_version = user_version(connection)?;
    let maximum_version = migrations.last().map_or(0, |migration| migration.version);
    if current_user_version > maximum_version {
        return Err(MigrationError::SchemaTooNew);
    }

    let recorded = recorded_migrations(connection)?;
    let pending: Vec<Migration> = migrations
        .iter()
        .copied()
        .filter(|migration| {
            !recorded
                .iter()
                .any(|record| record.version == migration.version)
        })
        .collect();
    match validate_recorded_migrations(&recorded, migrations, current_user_version) {
        Err(MigrationError::UserVersionMismatch) if !pending.is_empty() => {
            return Err(MigrationError::BackupRequired);
        }
        Err(error) => return Err(error),
        Ok(()) => {}
    }
    if pending.is_empty() {
        configure_for_business_use(connection)?;
        return Ok(Vec::new());
    }

    // A public authorization value is intentionally not trusted: only every
    // first-creation invariant together permits the initial migration.
    if !is_first_creation(connection, current_user_version, &recorded)? {
        return Err(MigrationError::BackupRequired);
    }
    // This is the first state-changing operation. For a fresh file it sets the
    // required page limits before the migration transaction creates any table.
    configure_for_business_use(connection)?;

    let transaction = connection.transaction_with_behavior(TransactionBehavior::Immediate)?;
    let mut applied = Vec::with_capacity(pending.len());
    for migration in pending {
        let sql =
            std::str::from_utf8(migration.sql).map_err(|_| MigrationError::InvalidMigrationSql)?;
        let checksum_sha256 = checksum(migration.sql);
        transaction.execute_batch(sql)?;
        transaction.execute(
            "INSERT INTO schema_migrations (version, name, checksum_sha256, app_version, pre_migration_backup_relpath, applied_at_ms) VALUES (?1, ?2, ?3, ?4, NULL, ?5)",
            params![migration.version, migration.name, checksum_sha256, app_version, now_ms],
        )?;
        transaction.pragma_update(None, "user_version", migration.version)?;
        applied.push(AppliedMigration {
            version: migration.version,
            name: migration.name.to_owned(),
            checksum_sha256,
        });
    }
    transaction.commit()?;
    Ok(applied)
}

fn configure_for_business_use(connection: &Connection) -> Result<(), MigrationError> {
    configure_business_connection(connection).map_err(|error| match error {
        super::connection::DatabaseError::Sqlite(sqlite) => MigrationError::Sqlite(sqlite),
        _ => MigrationError::Sqlite(rusqlite::Error::InvalidQuery),
    })
}

#[derive(Debug)]
pub(crate) struct MigrationRecord {
    pub version: i64,
    pub checksum_sha256: String,
}

pub(crate) fn current_schema_version(connection: &Connection) -> Result<i64, MigrationError> {
    user_version(connection)
}

pub(crate) fn validate_database_migration_chain(
    connection: &Connection,
    maximum_schema_version: i64,
) -> Result<usize, MigrationError> {
    let version = user_version(connection)?;
    if version > maximum_schema_version
        || version > MIGRATIONS.last().map_or(0, |migration| migration.version)
    {
        return Err(MigrationError::SchemaTooNew);
    }
    let records = recorded_migrations(connection)?;
    validate_recorded_migrations(&records, MIGRATIONS, version)?;
    if records.is_empty() || version == 0 {
        return Err(MigrationError::UserVersionMismatch);
    }
    Ok(records.len())
}

fn user_version(connection: &Connection) -> Result<i64, MigrationError> {
    connection
        .pragma_query_value(None, "user_version", |row| row.get(0))
        .map_err(Into::into)
}

fn recorded_migrations(connection: &Connection) -> Result<Vec<MigrationRecord>, MigrationError> {
    let exists: Option<i64> = connection
        .query_row(
            "SELECT 1 FROM sqlite_master WHERE type = 'table' AND name = 'schema_migrations'",
            [],
            |row| row.get(0),
        )
        .optional()?;
    if exists.is_none() {
        return Ok(Vec::new());
    }
    let mut statement = connection
        .prepare("SELECT version, checksum_sha256 FROM schema_migrations ORDER BY version")?;
    statement
        .query_map([], |row| {
            Ok(MigrationRecord {
                version: row.get(0)?,
                checksum_sha256: row.get(1)?,
            })
        })?
        .collect::<Result<Vec<_>, _>>()
        .map_err(Into::into)
}

fn validate_recorded_migrations(
    records: &[MigrationRecord],
    migrations: &[Migration],
    user_version: i64,
) -> Result<(), MigrationError> {
    let maximum_version = migrations.last().map_or(0, |migration| migration.version);
    if records
        .iter()
        .any(|record| record.version > maximum_version)
    {
        return Err(MigrationError::SchemaTooNew);
    }
    for (index, record) in records.iter().enumerate() {
        let Some(migration) = migrations.get(index) else {
            return Err(MigrationError::SchemaTooNew);
        };
        if migration.version != record.version {
            return Err(if record.version > migration.version {
                MigrationError::SchemaTooNew
            } else {
                MigrationError::UserVersionMismatch
            });
        }
        if checksum(migration.sql) != record.checksum_sha256 {
            return Err(MigrationError::ChecksumMismatch);
        }
    }
    let highest_recorded = records.last().map_or(0, |record| record.version);
    if highest_recorded != user_version {
        return Err(MigrationError::UserVersionMismatch);
    }
    Ok(())
}

fn is_first_creation(
    connection: &Connection,
    user_version: i64,
    migration_records: &[MigrationRecord],
) -> Result<bool, MigrationError> {
    if user_version != 0 || !migration_records.is_empty() {
        return Ok(false);
    }
    let object_count: i64 = connection.query_row(
        "SELECT count(*) FROM sqlite_master WHERE type IN ('table', 'index', 'trigger', 'view') AND name NOT LIKE 'sqlite_%'",
        [],
        |row| row.get(0),
    )?;
    Ok(object_count == 0)
}

fn checksum(bytes: &[u8]) -> String {
    format!("{:x}", Sha256::digest(bytes))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn injected_migration_failure_rolls_back_schema_record_and_user_version() {
        let database_file = tempfile::NamedTempFile::new().unwrap();
        let mut connection = Connection::open(database_file.path()).unwrap();
        let migrations = [Migration {
            version: 1,
            name: "broken",
            sql: b"CREATE TABLE only_rolled_back(value TEXT); THIS IS INVALID SQL;",
        }];
        let error = apply_registry(
            &mut connection,
            "test",
            MigrationAuthorization::FreshDatabase,
            1,
            &migrations,
        )
        .unwrap_err();
        assert_eq!(error.code(), "migration_failed");
        assert!(
            connection
                .prepare("SELECT * FROM only_rolled_back")
                .is_err()
        );
        assert_eq!(user_version(&connection).unwrap(), 0);
    }
}
