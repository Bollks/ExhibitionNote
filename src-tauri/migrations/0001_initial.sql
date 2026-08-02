CREATE TABLE schema_migrations (
  version INTEGER PRIMARY KEY,
  name TEXT NOT NULL,
  checksum_sha256 TEXT NOT NULL CHECK(length(checksum_sha256) = 64),
  app_version TEXT NOT NULL,
  pre_migration_backup_relpath TEXT,
  applied_at_ms INTEGER NOT NULL
);

CREATE TABLE app_settings (
  key TEXT PRIMARY KEY,
  value_json TEXT NOT NULL CHECK(length(CAST(value_json AS BLOB)) <= 65536),
  updated_at_ms INTEGER NOT NULL
);

CREATE TABLE exhibitions (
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
);

CREATE TABLE exhibition_attachments (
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
);

CREATE INDEX idx_exhibitions_calendar ON exhibitions(archived_at_ms, lifecycle_status, start_date, end_date_inclusive);
CREATE INDEX idx_exhibitions_updated ON exhibitions(updated_at_ms);
CREATE INDEX idx_attachments_exhibition ON exhibition_attachments(exhibition_id, created_at_ms);
CREATE INDEX idx_attachments_sha256 ON exhibition_attachments(sha256);
