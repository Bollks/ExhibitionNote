# ExhibitionNote Durable Local Data Core Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** 建立无需用户安装数据库软件、在应用与电脑重启后仍可靠存在的 generation store、SQLite 初始 Schema、启动安全门禁与类型化设置。

**Architecture:** Tauri 的 local app data 目录包含多个完整数据代和一个小型 active marker。应用只打开 marker 指向的 SQLite；首次建库先在全新代中初始化并验证，再发布 marker。Rust 统一配置 SQLite、安全检查、迁移与写入门禁，React 只通过受校验命令访问设置和启动状态。

**Tech Stack:** Tauri AppHandle paths、Rust、rusqlite bundled 0.40.1、tokio-rusqlite 0.7.0、SQLite WAL、serde、uuid v7、chrono/chrono-tz、Windows `FlushFileBuffers`/write-through rename、React/Zod/Vitest。

## Global Constraints

- SQLite 是内置库；不得要求用户安装 SQLite、Access 或数据库管理程序。Access 不能替代本计划的运行数据库。
- 正式根路径只能由 Tauri `app_local_data_dir()` 得到，测试才能注入临时根目录。
- 只有确认为真正首次启动时才创建空数据库；任何旧代、marker、journal、旧数据库或备份痕迹都会进入只读恢复状态。
- 本计划只允许真正首次建库使用 `FreshDatabase` 授权；任何非首次待执行迁移一律返回 `migration_backup_required`。Plan 06 完成验证备份收据与迁移协调器前，不存在可伪造的字符串授权入口。
- API Key 不属于本地数据库设置；本计划不创建任何 secret 字段。
- 不递归删除 generation、staging 或 quarantine。所有清理留给带 inventory 的后续服务逐文件处理。
- 本计划完成后冻结 `0001_initial.sql`，直到备份恢复计划完成；不得提前创建第二条迁移。

---

### Task 1: Create the Durable Generation Layout and Active Marker

**Files:**

- Create: `src-tauri/src/app_paths.rs`
- Create: `src-tauri/src/durable_fs.rs`
- Create: `src-tauri/src/generation/mod.rs`
- Create: `src-tauri/src/generation/marker.rs`
- Create: `src-tauri/src/generation/startup.rs`
- Create: `contracts/fixtures/storage/active-generation-v1.json`
- Create: `src-tauri/tests/generation_store.rs`
- Create: `src-tauri/tests/logging_sink.rs`
- Modify: `src-tauri/src/logging.rs`
- Modify: `src-tauri/src/lib.rs`
- Modify: `src-tauri/Cargo.toml`

**Interfaces:**

```rust
pub struct AppPaths {
    pub root: PathBuf,
    pub store: PathBuf,
    pub generations: PathBuf,
    pub staging: PathBuf,
    pub quarantine: PathBuf,
    pub backups: PathBuf,
    pub logs: PathBuf,
    pub active_marker: PathBuf,
    pub restore_journal: PathBuf,
}

pub struct GenerationLayout {
    pub id: Uuid,
    pub root: PathBuf,
    pub database: PathBuf,
    pub attachments: PathBuf,
}

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub struct ActiveGenerationMarkerV1 {
    pub format_version: u32,
    pub generation_id: Uuid,
}

pub trait DurableFs: Send + Sync {
    fn flush_file(&self, file: &File) -> Result<(), StorageError>;
    fn publish_new(&self, source: &Path, destination: &Path) -> Result<(), StorageError>;
    fn replace_atomically(&self, source: &Path, destination: &Path) -> Result<(), StorageError>;
}

pub enum GenerationDiscovery {
    FirstRun,
    Active(GenerationLayout),
    RecoveryRequired(RecoveryReason),
}
```

- [ ] **Step 1: Write the startup matrix before implementing paths**

The integration test must cover these exact cases:

```rust
#[test]
fn creates_nothing_when_marker_is_missing_but_data_traces_exist() {
    for trace in ["generation", "backup", "legacy_database", "restore_journal"] {
        let fixture = Fixture::with_trace(trace);
        assert!(matches!(fixture.discover(), GenerationDiscovery::RecoveryRequired(_)));
        assert_eq!(fixture.generation_count(), fixture.original_generation_count());
    }
}
```

Also test an empty root, a valid marker, invalid UUID, unknown marker version, unknown JSON fields, marker pointing to a missing generation, and a generation path represented only by its UUID. The marker is an on-disk format and therefore uses strict snake_case; test a byte-exact golden fixture rather than applying the camelCase Tauri DTO convention. Run:

```powershell
cargo test --manifest-path src-tauri/Cargo.toml --test generation_store
```

Expected: fail because path and marker types do not exist.

- [ ] **Step 2: Implement the fixed path layout and safe discovery**

The resolved tree is:

```text
<app-local-data>/
|- store/
|  |- generations/<uuid>/
|  |  |- exhibition-note.sqlite3
|  |  `- attachments/
|  |- active-generation.json
|  `- restore-journal.json
|- staging/
|- quarantine/
|- backups/
`- logs/
```

`generation(id)` joins a parsed UUID, never a caller-supplied path. Discovery treats a directory as a valid active generation only when it is a direct UUID child, is not a reparse point, and contains the expected database and attachments path.

- [ ] **Step 3: Make atomic marker publication fail safely under injection**

Add a fake `DurableFs` and require each injected boundary to leave the old marker readable:

```rust
for failure in [
    FailurePoint::Write,
    FailurePoint::Flush,
    FailurePoint::ReopenVerify,
    FailurePoint::AtomicReplace,
] {
    assert_old_marker_survives(failure);
}
```

Write marker JSON to a unique sibling temp file with `create_new`, close and flush it, reopen and strict-parse it, then call `replace_atomically`. On Windows, use `FlushFileBuffers`; use `MoveFileExW` with `MOVEFILE_WRITE_THROUGH`, adding `MOVEFILE_REPLACE_EXISTING` only for the marker replacement path. `publish_new` never replaces a target.

- [ ] **Step 4: Write a failing bounded-log-sink test**

The disk sink accepts only the closed `SafeEvent` type from Plan 01 and writes JSON Lines to `logs/events.jsonl`. Test exact path ownership, one JSON object per line, and a 5 MiB rotation boundary with at most `events.jsonl` and `events.previous.jsonl`. Rotation may remove only the explicit previous file and rename only the explicit current file; it never accepts a caller path or recursively touches `logs/`.

```powershell
cargo test --manifest-path src-tauri/Cargo.toml --test logging_sink
```

Expected: fail because `AppPaths.logs` is not connected to a disk sink.

- [ ] **Step 5: Bind safe diagnostics to the resolved logs directory**

Initialize the sink only after `AppPaths` succeeds. Serialize the enum-only event, never arbitrary maps or strings; on sink failure, keep the app usable and report only a fixed in-memory diagnostic code. Flush each error-level event and at orderly shutdown. The test uses a unique sentinel outside `SafeEvent` and proves it cannot enter either log file.

- [ ] **Step 6: Verify and commit**

```powershell
cargo test --manifest-path src-tauri/Cargo.toml --test generation_store --test logging_sink
cargo fmt --manifest-path src-tauri/Cargo.toml --all --check
cargo clippy --manifest-path src-tauri/Cargo.toml --all-targets -- -D warnings
git add src-tauri/src/app_paths.rs src-tauri/src/durable_fs.rs src-tauri/src/generation contracts/fixtures/storage/active-generation-v1.json src-tauri/src/logging.rs src-tauri/tests/generation_store.rs src-tauri/tests/logging_sink.rs src-tauri/src/lib.rs src-tauri/Cargo.toml src-tauri/Cargo.lock
git diff --cached --check
git commit -m "feat: add durable generation storage layout"
```

### Task 2: Initialize the Guarded SQLite Schema and Migration Engine

**Files:**

- Create: `src-tauri/migrations/0001_initial.sql`
- Create: `src-tauri/src/db/mod.rs`
- Create: `src-tauri/src/db/connection.rs`
- Create: `src-tauri/src/db/migrations.rs`
- Create: `src-tauri/src/db/verify.rs`
- Create: `src-tauri/tests/sqlite_connection.rs`
- Create: `src-tauri/tests/migration_contract.rs`
- Modify: `src-tauri/src/lib.rs`
- Modify: `src-tauri/Cargo.toml`

**Interfaces:**

```rust
pub struct Database {
    path: PathBuf,
    connection: tokio_rusqlite::Connection,
}

pub enum MigrationAuthorization {
    FreshDatabase,
}

pub struct DatabaseVerificationPolicy {
    pub maximum_schema_version: i64,
    pub maximum_bytes: u64,
    pub require_business_pragmas: bool,
}

pub async fn open_database(path: PathBuf) -> Result<Database, DatabaseError>;
pub fn configure_business_connection(connection: &rusqlite::Connection) -> Result<(), DatabaseError>;
pub fn apply_pending_migrations(
    connection: &mut rusqlite::Connection,
    app_version: &str,
    authorization: MigrationAuthorization,
    now_ms: i64,
) -> Result<Vec<AppliedMigration>, MigrationError>;
pub fn verify_database(path: &Path, policy: &DatabaseVerificationPolicy) -> Result<VerifiedDatabase, DatabaseError>;
```

- [ ] **Step 1: Write failing PRAGMA, Schema, and migration tests**

Require every business connection to set and read back:

```text
foreign_keys = 1
secure_delete = 1
busy_timeout = 5000
journal_mode = wal
synchronous = 2 (FULL)
page_size = 4096
max_page_count = 131072
```

Tests must also cover fresh migration, repeat-open idempotence, changed migration checksum, mismatched `user_version`, every non-fresh pending migration returning `migration_backup_required`, and transactional rollback after injected SQL failure.

```powershell
cargo test --manifest-path src-tauri/Cargo.toml --test sqlite_connection
cargo test --manifest-path src-tauri/Cargo.toml --test migration_contract
```

- [ ] **Step 2: Create the complete initial SQL Schema**

`0001_initial.sql` must create these exact columns and constraints; no additional business table is allowed:

```sql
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
```

Before this migration runs on a new file, set `page_size=4096` and `max_page_count=131072`. Rust domain validation remains responsible for real calendar dates, IANA time zones, URL scheme, UUIDs, and attachment filename shape.

- [ ] **Step 3: Implement checksummed migrations and verified open**

Embed migration bytes, calculate SHA-256 over the exact SQL bytes, and insert the checksum in the same transaction as the migration. Set `PRAGMA user_version` only inside that transaction. A recorded checksum mismatch or schema newer than the app returns read-only recovery, never an automatic empty database.

`verify_database` opens the path, enforces the 512 MiB file limit, runs `PRAGMA integrity_check`, requires an empty `foreign_key_check`, compares migration/user versions, and verifies the connection PRAGMAs.

- [ ] **Step 4: Prove persistence and deleted-content policy**

Write a record inside the test DB, close all handles, reopen it, and assert it remains. Delete a unique sentinel, run a checkpoint, and assert `secure_delete` reads back as `1`; Plan 06 will prove the sentinel is absent from `VACUUM INTO` artifacts.

- [ ] **Step 5: Run and commit**

```powershell
cargo test --manifest-path src-tauri/Cargo.toml --test sqlite_connection --test migration_contract
cargo test --manifest-path src-tauri/Cargo.toml
git add src-tauri/migrations src-tauri/src/db src-tauri/tests/sqlite_connection.rs src-tauri/tests/migration_contract.rs src-tauri/src/lib.rs src-tauri/Cargo.toml src-tauri/Cargo.lock
git diff --cached --check
git commit -m "feat: initialize guarded SQLite schema migrations"
```

### Task 3: Reconcile Startup and Gate All Future Writes

**Files:**

- Create: `src-tauri/src/state.rs`
- Create: `src-tauri/src/write_gate.rs`
- Create: `src-tauri/src/commands/startup.rs`
- Create: `src-tauri/tests/startup_runtime.rs`
- Create: `src/shared/contracts/startup.ts`
- Create: `src/features/settings/api/startup.ts`
- Create: `src/features/settings/pages/RecoveryRequiredPage.tsx`
- Create: `src/features/settings/pages/RecoveryRequiredPage.test.tsx`
- Modify: `src-tauri/src/generation/startup.rs`
- Modify: `src-tauri/src/commands/mod.rs`
- Modify: `src-tauri/src/lib.rs`
- Modify: `src/app/App.tsx`

**Interfaces:**

```rust
pub struct RuntimeServices {
    pub generation: GenerationLayout,
    pub database: Database,
    pub write_gate: Arc<DataWriteGate>,
}

pub struct DataWriteGate;
pub struct DataWritePermit {
    gate_id: Uuid,
    _guard: tokio::sync::OwnedMutexGuard<()>,
}

impl DataWriteGate {
    pub async fn acquire(self: &Arc<Self>) -> DataWritePermit;
    pub(crate) fn verify(&self, permit: &DataWritePermit) -> Result<(), WriteGateError>;
}

pub enum RuntimeMode {
    Ready(Arc<RuntimeServices>),
    RecoveryRequired(RecoveryReason),
}

pub struct AppState {
    pub runtime: tokio::sync::RwLock<RuntimeMode>,
}

#[tauri::command]
pub async fn get_startup_status(state: State<'_, AppState>) -> StartupStatusDto;
```

```ts
export type StartupStatus =
  | { mode: "ready"; generationId: string }
  | { mode: "recovery_required"; reason: string };
```

- [ ] **Step 1: Write failing first-run and recovery-mode tests**

Test that a true first run creates a unique staging generation, initializes and verifies its database, publishes the generation without replacement, then publishes the marker. Inject failure after every boundary and assert no marker points to an incomplete generation.

Also require `AppState::ready()` to reject every write attempt in recovery mode:

```rust
assert_eq!(state.ready().unwrap_err().code, "recovery_required");
```

```powershell
cargo test --manifest-path src-tauri/Cargo.toml --test startup_runtime
```

Expected: fail because the runtime gate and startup coordinator are not implemented. `DataWritePermit` fields and constructor remain private; a compile-fail doctest proves another module cannot fabricate one from a boolean, filename, UUID, or mutex guard.

- [ ] **Step 2: Implement startup reconciliation**

Sequence:

```text
discover
-> if true first run: create unique staging generation
-> create attachments directory
-> initialize database with FreshDatabase authorization
-> close and verify database
-> publish entire generation with no replacement
-> atomically publish active marker
-> reopen active database
-> Ready
```

A valid existing marker opens only that generation. Any ambiguity returns `RecoveryRequired` before opening a write connection.

- [ ] **Step 3: Build the read-only recovery screen**

The React test must prove business routes are not mounted in recovery mode and that the screen does not offer a destructive “create new database” shortcut. It may only explain the reason and say that verified restore choices will appear after the backup/restore phase.

```powershell
pnpm test:run src/features/settings/pages/RecoveryRequiredPage.test.tsx
```

- [ ] **Step 4: Verify, restart, and commit**

```powershell
cargo test --manifest-path src-tauri/Cargo.toml --test startup_runtime
pnpm test:run src/features/settings/pages/RecoveryRequiredPage.test.tsx
pnpm tauri dev
```

Create one clean test generation, close the app, reopen it, and confirm the generation ID remains identical.

```powershell
git add src-tauri/src/state.rs src-tauri/src/write_gate.rs src-tauri/src/commands/startup.rs src-tauri/src/generation/startup.rs src-tauri/tests/startup_runtime.rs src-tauri/src/commands/mod.rs src-tauri/src/lib.rs src/shared/contracts/startup.ts src/features/settings/api/startup.ts src/features/settings/pages/RecoveryRequiredPage.tsx src/features/settings/pages/RecoveryRequiredPage.test.tsx src/app/App.tsx
git diff --cached --check
git commit -m "feat: gate startup on a verified active data generation"
```

### Task 4: Persist Only Typed, Non-Secret Application Settings

**Files:**

- Create: `src-tauri/src/domain/settings.rs`
- Create: `src-tauri/src/db/settings_repository.rs`
- Create: `src-tauri/src/commands/settings.rs`
- Create: `src-tauri/tests/settings_repository.rs`
- Create: `src/shared/contracts/settings.ts`
- Create: `src/features/settings/api/settings.ts`
- Create: `src/features/settings/components/GeneralSettingsForm.tsx`
- Create: `src/features/settings/components/GeneralSettingsForm.test.tsx`
- Modify: `src-tauri/src/db/mod.rs`
- Modify: `src-tauri/src/commands/mod.rs`
- Modify: `src-tauri/src/lib.rs`
- Modify: `src/features/settings/pages/SettingsPage.tsx`

**Interfaces:**

```rust
pub struct AppSettingsDto {
    pub default_time_zone: String,
    pub deepseek_model: String,
    pub backup_policy: BackupPolicyDto,
    pub deepseek_notice_acknowledged: bool,
    pub ocr_benchmark_result: Option<OcrBenchmarkSummaryDto>,
}

#[tauri::command]
pub async fn get_app_settings(state: State<'_, AppState>) -> Result<AppSettingsDto, CommandErrorDto>;

#[tauri::command]
pub async fn update_app_settings(
    state: State<'_, AppState>,
    request: UpdateAppSettingsRequestDto,
) -> Result<AppSettingsDto, CommandErrorDto>;
```

```ts
export type AppSettings = {
  defaultTimeZone: string;
  deepseekModel: string;
  backupPolicy: {
    automaticIntervalHours: 24;
    dailyRetention: number;
    weeklyRetention: number;
    safetyRetention: number;
  };
  deepseekNoticeAcknowledged: boolean;
  ocrBenchmarkResult: null | {
    passed: boolean;
    measuredAtMs: number;
    reportSha256: string;
  };
};
```

- [ ] **Step 1: Write failing default, validation, and reopen tests**

The initial result is exactly:

```json
{
  "defaultTimeZone": "Asia/Shanghai",
  "deepseekModel": "deepseek-v4-flash",
  "backupPolicy": {
    "automaticIntervalHours": 24,
    "dailyRetention": 7,
    "weeklyRetention": 4,
    "safetyRetention": 3
  },
  "deepseekNoticeAcknowledged": false,
  "ocrBenchmarkResult": null
}
```

Test invalid IANA zones, unknown keys, model length outside 1–200 after trim, retention outside 1–100, value JSON over 64 KiB, transaction rollback, and close/reopen persistence.

```powershell
cargo test --manifest-path src-tauri/Cargo.toml --test settings_repository
```

Expected: fail because the typed settings repository does not exist.

- [ ] **Step 2: Implement an allowlisted repository**

Only these keys may be stored:

```text
default_time_zone
deepseek_model
backup_policy
deepseek_notice_acknowledged
ocr_benchmark_result
```

Parse `chrono_tz::Tz` in Rust. All updates take the global write gate and commit in one SQLite transaction. `automaticIntervalHours` is fixed at 24 for MVP; the UI displays but does not let the user choose an unsafe unsupported value.

- [ ] **Step 3: Add strict frontend schemas and a tested form**

The form edits the default IANA zone, model name, and retention counts. It never includes an API Key input—that belongs to the DeepSeek plan and Windows Credential Manager. Disable submit while saving; a double click produces one command.

- [ ] **Step 4: Run persistence acceptance and commit**

```powershell
cargo test --manifest-path src-tauri/Cargo.toml --test settings_repository
pnpm test:run src/features/settings/components/GeneralSettingsForm.test.tsx
pnpm verify
```

Change a setting, exit the app, reopen it, and confirm the saved value returns while the database path remains inside the app local data generation.

```powershell
git add src-tauri/src/domain/settings.rs src-tauri/src/db/settings_repository.rs src-tauri/src/db/mod.rs src-tauri/src/commands/settings.rs src-tauri/tests/settings_repository.rs src-tauri/src/commands/mod.rs src-tauri/src/lib.rs src/shared/contracts/settings.ts src/features/settings/api/settings.ts src/features/settings/components/GeneralSettingsForm.tsx src/features/settings/components/GeneralSettingsForm.test.tsx src/features/settings/pages/SettingsPage.tsx
git diff --cached --check
git commit -m "feat: persist validated non-secret application settings"
```

## Plan Acceptance Criteria

- [ ] The app embeds SQLite and never asks the user to install or configure a database.
- [ ] A true first launch creates one verified generation and an atomic marker; reopening uses the same generation.
- [ ] Ambiguous or damaged marker/data state enters read-only recovery and never silently creates an empty database.
- [ ] Every business connection has foreign keys, secure delete, WAL, FULL synchronous mode, a 5-second busy timeout, and the 512 MiB page ceiling.
- [ ] The exact initial tables, indexes, constraints, migration checksum, and user version are verified in tests.
- [ ] Settings persist after app and computer restart, but no API Key or other secret exists in SQLite.
- [ ] The runtime exposes one global write gate for attachments, backups, imports, migrations, and restore in Plans 05–07.
- [ ] `pnpm verify` and all named Rust integration tests pass with fresh results.
