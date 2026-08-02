use rusqlite::Connection;

use super::connection::DatabaseError;

const EXPECTED_OBJECTS: &[(&str, &str)] = &[
    ("index", "idx_attachments_exhibition"),
    ("index", "idx_attachments_sha256"),
    ("index", "idx_exhibitions_calendar"),
    ("index", "idx_exhibitions_updated"),
    ("index", "sqlite_autoindex_app_settings_1"),
    ("index", "sqlite_autoindex_exhibition_attachments_1"),
    ("index", "sqlite_autoindex_exhibition_attachments_2"),
    ("index", "sqlite_autoindex_exhibitions_1"),
    ("table", "app_settings"),
    ("table", "exhibition_attachments"),
    ("table", "exhibitions"),
    ("table", "schema_migrations"),
];

const SCHEMA_MIGRATIONS_SQL: &str = r#"CREATE TABLE schema_migrations (
  version INTEGER PRIMARY KEY,
  name TEXT NOT NULL,
  checksum_sha256 TEXT NOT NULL CHECK(length(checksum_sha256) = 64),
  app_version TEXT NOT NULL,
  pre_migration_backup_relpath TEXT,
  applied_at_ms INTEGER NOT NULL
)"#;

const APP_SETTINGS_SQL: &str = r#"CREATE TABLE app_settings (
  key TEXT PRIMARY KEY,
  value_json TEXT NOT NULL CHECK(length(CAST(value_json AS BLOB)) <= 65536),
  updated_at_ms INTEGER NOT NULL
)"#;

const EXHIBITIONS_SQL: &str = r#"CREATE TABLE exhibitions (
  id TEXT PRIMARY KEY,
  name TEXT NOT NULL CHECK(length(trim(name)) BETWEEN 1 AND 500),
  date_kind TEXT NOT NULL CHECK(date_kind IN ('unknown','single_day','range')),
  start_date TEXT,
  end_date_inclusive TEXT,
  time_zone TEXT NOT NULL,
  venue_name TEXT CHECK(venue_name IS NULL OR length(venue_name) <= 1000),
  address TEXT CHECK(address IS NULL OR length(address) <= 1000),
  opening_hours_text TEXT CHECK(opening_hours_text IS NULL OR length(opening_hours_text) <= 2000),
  ticket_price_text TEXT CHECK(ticket_price_text IS NULL OR length(ticket_price_text) <= 2000),
  original_text TEXT NOT NULL DEFAULT '' CHECK(length(CAST(original_text AS BLOB)) <= 1048576),
  source_url TEXT CHECK(source_url IS NULL OR length(source_url) <= 2048),
  notes TEXT CHECK(notes IS NULL OR length(notes) <= 5000),
  created_via TEXT NOT NULL CHECK(created_via IN ('manual','deepseek_confirmed','json_import','csv_import','package_import')),
  lifecycle_status TEXT NOT NULL CHECK(lifecycle_status IN ('active','cancelled')),
  archived_at_ms INTEGER,
  extraction_model TEXT,
  extraction_schema_version INTEGER,
  confirmed_at_ms INTEGER NOT NULL,
  revision INTEGER NOT NULL CHECK(revision >= 1),
  created_at_ms INTEGER NOT NULL,
  updated_at_ms INTEGER NOT NULL,
  CHECK(
    (date_kind = 'unknown' AND start_date IS NULL AND end_date_inclusive IS NULL) OR
    (date_kind = 'single_day' AND start_date IS NOT NULL AND end_date_inclusive = start_date) OR
    (date_kind = 'range' AND start_date IS NOT NULL AND end_date_inclusive IS NOT NULL AND end_date_inclusive >= start_date)
  )
)"#;

const EXHIBITION_ATTACHMENTS_SQL: &str = r#"CREATE TABLE exhibition_attachments (
  id TEXT PRIMARY KEY,
  exhibition_id TEXT NOT NULL REFERENCES exhibitions(id) ON DELETE CASCADE,
  kind TEXT NOT NULL CHECK(kind = 'source_image'),
  relative_path TEXT NOT NULL UNIQUE,
  mime_type TEXT NOT NULL CHECK(mime_type = 'image/webp'),
  width INTEGER NOT NULL CHECK(width > 0),
  height INTEGER NOT NULL CHECK(height > 0),
  file_size INTEGER NOT NULL CHECK(file_size >= 0),
  sha256 TEXT NOT NULL CHECK(length(sha256) = 64),
  created_at_ms INTEGER NOT NULL
)"#;

const EXPECTED_SQL: &[(&str, &str)] = &[
    (
        "idx_attachments_exhibition",
        "CREATE INDEX idx_attachments_exhibition ON exhibition_attachments(exhibition_id, created_at_ms)",
    ),
    (
        "idx_attachments_sha256",
        "CREATE INDEX idx_attachments_sha256 ON exhibition_attachments(sha256)",
    ),
    (
        "idx_exhibitions_calendar",
        "CREATE INDEX idx_exhibitions_calendar ON exhibitions(archived_at_ms, lifecycle_status, start_date, end_date_inclusive)",
    ),
    (
        "idx_exhibitions_updated",
        "CREATE INDEX idx_exhibitions_updated ON exhibitions(updated_at_ms)",
    ),
    ("app_settings", APP_SETTINGS_SQL),
    ("exhibition_attachments", EXHIBITION_ATTACHMENTS_SQL),
    ("exhibitions", EXHIBITIONS_SQL),
    ("schema_migrations", SCHEMA_MIGRATIONS_SQL),
];

#[derive(Debug, PartialEq, Eq)]
struct Column {
    cid: i64,
    name: String,
    declared_type: String,
    not_null: i64,
    default_sql: Option<String>,
    primary_key_position: i64,
}

#[derive(Clone, Copy)]
struct ExpectedColumn {
    name: &'static str,
    declared_type: &'static str,
    not_null: i64,
    default_sql: Option<&'static str>,
    primary_key_position: i64,
}

const SCHEMA_MIGRATIONS_COLUMNS: &[ExpectedColumn] = &[
    column("version", "INTEGER", 0, None, 1),
    column("name", "TEXT", 1, None, 0),
    column("checksum_sha256", "TEXT", 1, None, 0),
    column("app_version", "TEXT", 1, None, 0),
    column("pre_migration_backup_relpath", "TEXT", 0, None, 0),
    column("applied_at_ms", "INTEGER", 1, None, 0),
];

const APP_SETTINGS_COLUMNS: &[ExpectedColumn] = &[
    column("key", "TEXT", 0, None, 1),
    column("value_json", "TEXT", 1, None, 0),
    column("updated_at_ms", "INTEGER", 1, None, 0),
];

const EXHIBITIONS_COLUMNS: &[ExpectedColumn] = &[
    column("id", "TEXT", 0, None, 1),
    column("name", "TEXT", 1, None, 0),
    column("date_kind", "TEXT", 1, None, 0),
    column("start_date", "TEXT", 0, None, 0),
    column("end_date_inclusive", "TEXT", 0, None, 0),
    column("time_zone", "TEXT", 1, None, 0),
    column("venue_name", "TEXT", 0, None, 0),
    column("address", "TEXT", 0, None, 0),
    column("opening_hours_text", "TEXT", 0, None, 0),
    column("ticket_price_text", "TEXT", 0, None, 0),
    column("original_text", "TEXT", 1, Some("''"), 0),
    column("source_url", "TEXT", 0, None, 0),
    column("notes", "TEXT", 0, None, 0),
    column("created_via", "TEXT", 1, None, 0),
    column("lifecycle_status", "TEXT", 1, None, 0),
    column("archived_at_ms", "INTEGER", 0, None, 0),
    column("extraction_model", "TEXT", 0, None, 0),
    column("extraction_schema_version", "INTEGER", 0, None, 0),
    column("confirmed_at_ms", "INTEGER", 1, None, 0),
    column("revision", "INTEGER", 1, None, 0),
    column("created_at_ms", "INTEGER", 1, None, 0),
    column("updated_at_ms", "INTEGER", 1, None, 0),
];

const EXHIBITION_ATTACHMENTS_COLUMNS: &[ExpectedColumn] = &[
    column("id", "TEXT", 0, None, 1),
    column("exhibition_id", "TEXT", 1, None, 0),
    column("kind", "TEXT", 1, None, 0),
    column("relative_path", "TEXT", 1, None, 0),
    column("mime_type", "TEXT", 1, None, 0),
    column("width", "INTEGER", 1, None, 0),
    column("height", "INTEGER", 1, None, 0),
    column("file_size", "INTEGER", 1, None, 0),
    column("sha256", "TEXT", 1, None, 0),
    column("created_at_ms", "INTEGER", 1, None, 0),
];

const EXPECTED_COLUMNS: &[(&str, &[ExpectedColumn])] = &[
    ("app_settings", APP_SETTINGS_COLUMNS),
    ("exhibition_attachments", EXHIBITION_ATTACHMENTS_COLUMNS),
    ("exhibitions", EXHIBITIONS_COLUMNS),
    ("schema_migrations", SCHEMA_MIGRATIONS_COLUMNS),
];

const fn column(
    name: &'static str,
    declared_type: &'static str,
    not_null: i64,
    default_sql: Option<&'static str>,
    primary_key_position: i64,
) -> ExpectedColumn {
    ExpectedColumn {
        name,
        declared_type,
        not_null,
        default_sql,
        primary_key_position,
    }
}

pub(crate) fn verify_exact_schema(connection: &Connection) -> Result<(), DatabaseError> {
    let mut statement = connection.prepare(
        "SELECT type, name FROM sqlite_master \
         WHERE type IN ('table', 'index', 'view', 'trigger') ORDER BY type, name",
    )?;
    let objects = statement
        .query_map([], |row| {
            Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?))
        })?
        .collect::<Result<Vec<_>, _>>()?;
    if objects.len() != EXPECTED_OBJECTS.len()
        || objects.iter().zip(EXPECTED_OBJECTS).any(
            |((actual_type, actual_name), (expected_type, expected_name))| {
                actual_type != expected_type || actual_name != expected_name
            },
        )
    {
        return Err(DatabaseError::SchemaDrift);
    }

    for (name, expected_sql) in EXPECTED_SQL {
        let actual_sql: String = connection.query_row(
            "SELECT sql FROM sqlite_master WHERE name = ?1",
            [name],
            |row| row.get(0),
        )?;
        if canonical_sql(&actual_sql) != canonical_sql(expected_sql) {
            return Err(DatabaseError::SchemaDrift);
        }
    }

    for (table, expected_columns) in EXPECTED_COLUMNS {
        let mut statement = connection.prepare(&format!("PRAGMA table_info({table})"))?;
        let actual_columns = statement
            .query_map([], |row| {
                Ok(Column {
                    cid: row.get(0)?,
                    name: row.get(1)?,
                    declared_type: row.get(2)?,
                    not_null: row.get(3)?,
                    default_sql: row.get(4)?,
                    primary_key_position: row.get(5)?,
                })
            })?
            .collect::<Result<Vec<_>, _>>()?;
        if !columns_match(&actual_columns, expected_columns) {
            return Err(DatabaseError::SchemaDrift);
        }
    }

    Ok(())
}

fn columns_match(actual: &[Column], expected: &[ExpectedColumn]) -> bool {
    actual.len() == expected.len()
        && actual
            .iter()
            .zip(expected)
            .enumerate()
            .all(|(index, (actual, expected))| {
                actual.cid == index as i64
                    && actual.name == expected.name
                    && actual.declared_type == expected.declared_type
                    && actual.not_null == expected.not_null
                    && actual.default_sql.as_deref() == expected.default_sql
                    && actual.primary_key_position == expected.primary_key_position
            })
}

fn canonical_sql(sql: &str) -> String {
    sql.split_ascii_whitespace().collect::<Vec<_>>().join(" ")
}
