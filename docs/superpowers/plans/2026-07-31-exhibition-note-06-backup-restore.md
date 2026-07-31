# ExhibitionNote Backup and Restore Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** 交付可验证、可恢复的自动/手动数据库与附件备份，并用 restore journal 和整代切换保证迁移、恢复或断电失败时 active marker 永不指向半成品。

**Architecture:** 所有数据变更由调用方一次取得不可伪造的 `DataWritePermit`。备份用同一 permit 执行 `VACUUM INTO`、复制数据库引用附件、构建并验证 STORE ZIP；安全备份调用方继续持有该 permit 直到迁移、导入或恢复提交，既不重入写锁，也不存在 backup→commit 间隙。恢复先完整验证和构造新 generation，再以 journal 状态机发布候选代并原子替换 active marker，失败则切回完整旧代。

**Tech Stack:** rusqlite `VACUUM INTO`、zip 8.6 STORE、SHA-256、Windows `FlushFileBuffers`/`MoveFileExW`、Tauri commands、Tokio scheduler、Win32 `WM_POWERBROADCAST`、React settings/recovery UI。

## Global Constraints

- 不直接复制活动 WAL 数据库；备份中不包含 `-wal` 或 `-shm`。
- 自产备份只有在临时 ZIP 通过与恢复入口相同的完整验证并耐久发布后才算成功。
- 迁移、导入和普通恢复开始前必须成功创建对应安全备份；失败立即停止后续写操作。
- 恢复从不原地覆盖当前 generation，也不修改 Windows Credential Manager 中的 DeepSeek API Key。
- ZIP 解压严格限制路径、链接、数量、实际字节与比例；验证器不信任中央目录声明。
- 保留策略与恢复清理只逐个操作验证后的明确文件；不递归删除目录。
- 手动备份不自动删除。删除 Exhibition 不追溯修改旧备份；界面必须说明备份含原始文字和条件图片。
- 当前正式数据集上限：净化数据库 ≤512 MiB、附件 ≤9,998 个且单个 ≤25 MiB、数据库加附件 ≤2 GiB、artifact 条目总数 ≤10,000。

---

### Task 1: Build a Verified VACUUM Snapshot and STORE Backup Artifact

**Files:**

- Create: `src-tauri/src/artifact/mod.rs`
- Create: `src-tauri/src/artifact/manifest.rs`
- Create: `src-tauri/src/artifact/path_policy.rs`
- Create: `src-tauri/src/artifact/archive.rs`
- Create: `src-tauri/src/services/backup/mod.rs`
- Create: `src-tauri/src/services/backup/snapshot.rs`
- Create: `src-tauri/src/services/backup/service.rs`
- Create: `src-tauri/src/services/backup/types.rs`
- Create: `contracts/fixtures/artifact/backup-manifest-v1.json`
- Create: `src-tauri/tests/backup_artifact.rs`
- Create: `src-tauri/tests/archive_security.rs`
- Modify: `src-tauri/src/state.rs`
- Modify: `src-tauri/src/lib.rs`
- Modify: `src-tauri/Cargo.toml`

**Interfaces:**

```rust
#[derive(Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ArtifactKind { Backup, PortableExport }

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BackupKind { Automatic, Manual, PreMigration, PreImport, PreRestore }

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub struct ManifestEntryV1 {
    pub relative_path: String,
    pub byte_length: u64,
    pub sha256: String,
}

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub struct ArtifactManifestV1 {
    pub format_version: u32,
    pub artifact_kind: ArtifactKind,
    pub app_version: String,
    pub database_schema_version: i64,
    pub created_at_ms: i64,
    pub backup_kind: Option<BackupKind>,
    pub entries: Vec<ManifestEntryV1>,
}

pub struct ArchivePolicy {
    pub expected_kind: ArtifactKind,
    pub require_store: bool,
    pub max_entries: usize,
    pub max_entry_bytes: u64,
    pub max_total_uncompressed: u64,
    pub max_compression_ratio: u64,
}

pub fn create_vacuum_snapshot(
    connection: &Connection,
    staging_database_path: &Path,
    active_attachment_root: &Path,
    staging_attachment_root: &Path,
) -> Result<VerifiedSnapshot, BackupError>;

pub fn build_store_archive(
    snapshot: &VerifiedSnapshot,
    manifest: &ArtifactManifestV1,
    destination_path: &Path,
) -> Result<(), ArtifactError>;

pub fn validate_archive(
    archive_path: &Path,
    policy: &ArchivePolicy,
) -> Result<VerifiedArtifact, ArtifactError>;

pub fn extract_verified_archive(
    artifact: &VerifiedArtifact,
    destination_root: &Path,
) -> Result<ExtractedArtifact, ArtifactError>;

pub struct VerifiedBackupReceipt {
    summary: BackupSummary,
    manifest_sha256: [u8; 32],
}

impl VerifiedBackupReceipt {
    pub fn summary(&self) -> &BackupSummary;
}

pub trait SafetyBackup: Send + Sync {
    async fn create_verified_with_permit(
        &self,
        permit: &DataWritePermit,
        kind: BackupKind,
    )
        -> Result<VerifiedBackupReceipt, BackupError>;
}
```

- [ ] **Step 1: Write the archive rejection matrix first**

Tests must reject: missing/duplicate manifest, unknown manifest keys/version, kind mismatch, missing/extra payload, duplicate normalized path, absolute/UNC/drive/backslash/`.`/`..` path, symlink or reparse metadata, wrong size/hash, more than 10,000 entries, one entry over 512 MiB, actual total over 2 GiB, or ratio over 1,000:1.

Allowed payload names are exactly:

```text
database.sqlite3
attachments/<uuid>.webp
```

`manifest.json` appears exactly once and does not list/hash itself. Run:

```powershell
cargo test --manifest-path src-tauri/Cargo.toml --test archive_security
```

- [ ] **Step 2: Implement the strict manifest and streaming validator**

On-disk manifest and enum names use strict `snake_case`; Tauri DTOs remain camelCase. Use `#[serde(deny_unknown_fields)]` and a golden `manifest.json` fixture that round-trips exact bytes. A backup requires `artifact_kind=backup` and a `backup_kind`; portable export forbids `backup_kind`. Normalize only UTF-8 forward-slash relative paths. During extraction, count actual streamed bytes and create every staging target with `create_new`; stop immediately on any budget violation.

- [ ] **Step 3: Write failing snapshot consistency and deletion-sentinel tests**

Create a WAL-active database, write then delete a unique sentinel, and back it up. Require:

```rust
assert!(!snapshot_bytes.windows(sentinel.len()).any(|w| w == sentinel));
assert!(!archive_names.iter().any(|n| n.ends_with("-wal") || n.ends_with("-shm")));
```

Also alter an attachment during a controlled attempted backup and prove the write gate prevents a mixed database/attachment set. `secure_delete=1` is proven separately by Plan 02's connection-factory test on every business connection; reopening a snapshot and setting/querying a connection-local PRAGMA is not accepted as evidence about how deleted bytes were produced.

- [ ] **Step 4: Implement the two-stage backup pipeline**

The public manual/automatic convenience path acquires one `DataWritePermit` and calls `create_verified_with_permit`; migration/import/restore callers pass the permit they already own. The backup service verifies the permit belongs to the runtime gate and never attempts to acquire that gate itself. While the caller-owned permit remains held:

```text
VACUUM INTO unique nonexistent staging/database.sqlite3
-> close and FlushFileBuffers
-> reopen: size, integrity_check, foreign_key_check, Schema, PRAGMA
-> read attachment inventory from snapshot/current locked state
-> copy each referenced regular non-reparse UUID.webp to immutable staging
-> close/flush/reopen/hash every copy
-> build/close/flush STORE ZIP
-> validate recovery policy
-> publish with write-through no-replace rename
-> reopen and validate again
```

Every payload entry uses `CompressionMethod::Stored`. Only the caller decides when to release the permit: immediately after an ordinary manual/automatic backup, or after its dependent migration/import/restore commits. Any failure removes only this operation's explicit temp files or moves them to quarantine by inventory.

- [ ] **Step 5: Inject durability failures at every visibility boundary**

Use fake `DurableFs` failures for snapshot write/flush/reopen, attachment copy/flush/reopen, ZIP write/flush/reopen, final publish, and final reopen. No final backup filename may exist before full validation; no visible file may refer to an unflushed payload.

- [ ] **Step 6: Verify and commit**

```powershell
cargo test --manifest-path src-tauri/Cargo.toml --test archive_security --test backup_artifact -- --nocapture
cargo test --manifest-path src-tauri/Cargo.toml
git add src-tauri/src/artifact src-tauri/src/services/backup contracts/fixtures/artifact/backup-manifest-v1.json src-tauri/tests/archive_security.rs src-tauri/tests/backup_artifact.rs src-tauri/src/state.rs src-tauri/src/lib.rs src-tauri/Cargo.toml src-tauri/Cargo.lock
git diff --cached --check
git commit -m "feat: create verified vacuum backup artifacts"
```

### Task 2: Add Automatic Scheduling, Retention, Migration Safety, and Backup UI

**Files:**

- Create: `src-tauri/src/services/backup/coordinator.rs`
- Create: `src-tauri/src/services/backup/scheduler.rs`
- Create: `src-tauri/src/services/backup/retention.rs`
- Create: `src-tauri/src/services/power_resume.rs`
- Create: `src-tauri/src/commands/backup.rs`
- Create: `src-tauri/src/commands/app_directories.rs`
- Create: `src-tauri/tests/backup_scheduler.rs`
- Create: `src-tauri/tests/backup_retention.rs`
- Create: `src-tauri/tests/migration_backup.rs`
- Create: `src-tauri/tests/generation_startup_migration.rs`
- Create: `src/shared/contracts/backup.ts`
- Create: `src/features/backup/api/backups.ts`
- Create: `src/features/backup/components/BackupRestorePanel.tsx`
- Create: `src/features/backup/components/BackupRestorePanel.test.tsx`
- Modify: `src-tauri/src/db/migrations.rs`
- Modify: `src-tauri/src/generation/startup.rs`
- Modify: `src-tauri/src/domain/settings.rs`
- Modify: `src-tauri/src/db/settings_repository.rs`
- Modify: `src-tauri/src/commands/mod.rs`
- Modify: `src-tauri/src/lib.rs`
- Modify: `src/features/settings/pages/SettingsPage.tsx`

**Interfaces:**

```rust
pub enum BackupRequestOutcome { Started(BackupSummary), AlreadyRunning, NotDue }

pub struct BackupCoordinator;
impl BackupCoordinator {
    pub async fn request(&self, kind: BackupKind)
        -> Result<BackupRequestOutcome, BackupError>;
}

pub struct VerifiedPreMigrationAuthorization {
    backup_file_name: String,
    manifest_sha256: [u8; 32],
}

pub struct VerifiedRestoreSourceAuthorization {
    source_manifest_sha256: [u8; 32],
    candidate_generation_id: Uuid,
}

pub enum MigrationAuthorization {
    FreshDatabase,
    LivePreMigration(VerifiedPreMigrationAuthorization),
    RestoreSource(VerifiedRestoreSourceAuthorization),
}

pub struct MigrationCoordinator;
impl MigrationCoordinator {
    pub async fn apply_live_pending(
        &self,
        gate: &Arc<DataWriteGate>,
        database: &Database,
    ) -> Result<Vec<AppliedMigration>, MigrationError>;
}

pub trait Clock: Send + Sync { fn now_ms(&self) -> i64; }
pub trait ResumeEvents: Send + Sync { fn subscribe(&self) -> ResumeReceiver; }

pub fn select_retained_backups(verified: &[BackupSummary]) -> RetentionDecision;

pub async fn create_manual_backup(
    state: State<'_, AppState>,
) -> Result<BackupRequestOutcomeDto, CommandErrorDto>;

pub async fn list_backups(
    state: State<'_, AppState>,
) -> Result<Vec<BackupSummaryDto>, CommandErrorDto>;

pub async fn verify_backup(
    state: State<'_, AppState>,
    file_name: String,
) -> Result<BackupVerificationDto, CommandErrorDto>;

pub async fn delete_backup(
    state: State<'_, AppState>,
    file_name: String,
) -> Result<(), CommandErrorDto>;

pub async fn open_data_directory(
    state: State<'_, AppState>,
) -> Result<(), CommandErrorDto>;

pub async fn open_backup_directory(
    state: State<'_, AppState>,
) -> Result<(), CommandErrorDto>;
```

- [ ] **Step 1: Write the fake-clock single-flight scheduler tests**

Cover app startup at 23:59:59 and exactly 24 hours, multiple 30-minute ticks, a resume event, clock jump, and concurrent manual/automatic requests. At most one job may run or queue:

```rust
assert_eq!(coordinator.request(Automatic).await?, Started(_));
assert_eq!(coordinator.request(Automatic).await?, AlreadyRunning);
```

```powershell
cargo test --manifest-path src-tauri/Cargo.toml --test backup_scheduler
```

Expected: fail because the coordinator and fake-clock scheduler do not exist.

Store last successful automatic time in a new internal allowlisted setting `backup_runtime_state`; it is never user-exportable.

- [ ] **Step 2: Implement the 24-hour scheduler and Windows resume signal**

After main-window startup completes, check due status. Recheck every 30 minutes. On Windows, subclass the existing main HWND only for `WM_POWERBROADCAST`; emit one event for `PBT_APMRESUMEAUTOMATIC`, call `DefSubclassProc` for all messages, and remove the subclass on shutdown. Keep this behind `ResumeEvents` so tests do not need sleep/resume.

- [ ] **Step 3: Write and implement deterministic retention**

Using UTC creation dates, keep the newest backup for the most recent seven distinct days and the newest for the most recent four distinct ISO weeks, taking the union. Keep newest three separately for each of `pre_migration`, `pre_import`, and `pre_restore`. Never automatically remove manual, invalid, unverified, or unrecognized files.

Only after a new backup is durably published may retention walk the already validated deletion list and remove each explicit file individually.

- [ ] **Step 4: Connect verified pre-migration backup authorization**

Fresh database remains exempt. `MigrationCoordinator::apply_live_pending` acquires one `DataWritePermit`, checks pending migrations again under that permit, calls `create_verified_with_permit(&permit, PreMigration)`, converts the private receipt into `VerifiedPreMigrationAuthorization`, and retains the same permit through the migration transaction commit. The receipt/authorization fields are private to the backup/migration modules; no constructor accepts a filename, path, boolean, UUID, or frontend value. Only after revalidating the kind/hash may the low-level engine insert the direct backup filename into `schema_migrations.pre_migration_backup_relpath`. A compile-fail doctest proves callers cannot construct either sealed authorization, and forged filename tests never reach migration SQL. Backup/receipt failure leaves SQL and `user_version` untouched. The `RestoreSource` variant is not accepted for an active generation; Task 3 can create it only from a verified source artifact and it is valid solely for its encoded staging candidate generation.

Connect this coordinator to the production generation startup path. After the active generation and its older supported Schema pass structural/integrity/foreign-key checks, but before startup returns `Ready`, `generation/startup.rs` calls `apply_live_pending`. A real test-only `0002` registry under the existing `e2e` feature must prove startup performs `pre_migration -> migration commit -> Ready` while holding the same permit; backup or migration failure must leave the old Schema active and return the existing recoverable startup error instead of opening the business UI. Production still ships only real migrations.

- [ ] **Step 5: Add the settings panel and fixed-directory open commands**

The panel shows the fixed 24-hour policy, retention counts, running state, verified status, and `立即备份`. Disable the button during a task. Backup filenames are direct allowlisted names; commands never accept arbitrary paths. Delete requires confirmation and removes one selected file.

Before opening data or backup directories, show: `此目录可能包含展览原文和图片，请谨慎复制或分享。` Rust commands open only the pre-resolved app-owned directories through `ShellExecuteW`; no path argument comes from the frontend.

- [ ] **Step 6: Verify and commit**

```powershell
cargo test --manifest-path src-tauri/Cargo.toml --test backup_scheduler --test backup_retention --test migration_backup --test generation_startup_migration --features e2e
pnpm test:run src/features/backup/components/BackupRestorePanel.test.tsx
pnpm verify
git add src-tauri/src/services/backup/coordinator.rs src-tauri/src/services/backup/scheduler.rs src-tauri/src/services/backup/retention.rs src-tauri/src/services/power_resume.rs src-tauri/src/commands/backup.rs src-tauri/src/commands/app_directories.rs src-tauri/tests/backup_scheduler.rs src-tauri/tests/backup_retention.rs src-tauri/tests/migration_backup.rs src-tauri/tests/generation_startup_migration.rs src-tauri/src/db/migrations.rs src-tauri/src/generation/startup.rs src-tauri/src/domain/settings.rs src-tauri/src/db/settings_repository.rs src-tauri/src/commands/mod.rs src-tauri/src/lib.rs src/shared/contracts/backup.ts src/features/backup src/features/settings/pages/SettingsPage.tsx
git diff --cached --check
git commit -m "feat: schedule and manage verified local backups"
```

### Task 3: Restore Through a Journaled Whole-Generation Switch

**Files:**

- Create: `src-tauri/src/generation/restore_journal.rs`
- Create: `contracts/fixtures/artifact/restore-journal-v1.json`
- Create: `src-tauri/src/services/restore/mod.rs`
- Create: `src-tauri/src/services/restore/service.rs`
- Create: `src-tauri/src/services/restore/reconcile.rs`
- Create: `src-tauri/src/commands/restore.rs`
- Create: `src-tauri/tests/restore_state_machine.rs`
- Create: `src/shared/contracts/restore.ts`
- Create: `src/features/backup/api/restore.ts`
- Create: `src/features/backup/components/RestoreConfirmDialog.tsx`
- Create: `src/features/backup/components/RestoreConfirmDialog.test.tsx`
- Modify: `src-tauri/src/generation/startup.rs`
- Modify: `src-tauri/src/state.rs`
- Modify: `src-tauri/src/commands/mod.rs`
- Modify: `src-tauri/src/lib.rs`
- Modify: `src/features/backup/components/BackupRestorePanel.tsx`

**Interfaces:**

```rust
#[derive(Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RestoreJournalState {
    Prepared,
    CandidateReady,
    MarkerSwitched,
    Verified,
    RolledBack,
}

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub struct RestoreJournalV1 {
    pub format_version: u32,
    pub operation_id: Uuid,
    pub old_generation_id: Uuid,
    pub new_generation_id: Uuid,
    pub staging_relative_path: String,
    pub candidate_database_sha256: String,
    pub candidate_manifest_sha256: String,
    pub pre_restore_receipt: Option<PreRestoreReceiptV1>,
    pub emergency_without_pre_restore: bool,
    pub state: RestoreJournalState,
}

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub struct PreRestoreReceiptV1 {
    pub backup_file_name: String,
    pub manifest_sha256: String,
}

pub enum RestoreAuthorization {
    Normal,
    Emergency { data_loss_acknowledged: bool },
}

pub async fn restore_backup(
    state: State<'_, AppState>,
    file_name: String,
    emergency_acknowledged: bool,
) -> Result<RestoreResultDto, CommandErrorDto>;
```

- [ ] **Step 1: Write the pure state-machine tests first**

Require only:

```text
prepared -> candidate_ready -> marker_switched -> verified
prepared -> rolled_back
candidate_ready -> rolled_back
marker_switched -> rolled_back
```

Reject unknown/backward/skipped transitions, mismatched operation/generation IDs, absolute/traversal staging paths, and unknown JSON fields. Enforce the invariant `pre_restore_receipt.is_some() && !emergency_without_pre_restore` for normal restore, or `pre_restore_receipt.is_none() && emergency_without_pre_restore` for emergency restore; no third combination is valid. The journal/state/field names are strict snake_case on disk and have a byte-exact golden fixture; Tauri DTOs remain camelCase. Each journal update uses sibling temp → flush → reopen/strict parse → atomic replace.

```powershell
cargo test --manifest-path src-tauri/Cargo.toml --test restore_state_machine
```

Expected: fail because the journal state machine is not implemented.

- [ ] **Step 2: Implement candidate extraction and validation**

Normal flow:

```text
validate backup artifact_kind
-> extract under hardened policy into unique staging
-> rename artifact database.sqlite3 to candidate runtime exhibition-note.sqlite3
-> verify hashes/database/attachments
-> if older supported Schema: create sealed RestoreSource authorization from the verified source artifact plus candidate generation ID, then migrate only that staging candidate
-> close/flush/reopen and verify again
```

Reject a newer Schema or incomplete migration chain without touching current runtime. `RestoreSource` can never authorize migration of the active generation, and a `LivePreMigration` authorization can never be reused for a restore candidate. The original ZIP remains unchanged.

- [ ] **Step 3: Implement the locked switch sequence**

After the candidate is fully verified, acquire one `DataWritePermit`. Revalidate the chosen source artifact/candidate under the permit, then use the still-open active database to call `create_verified_with_permit(&permit, PreRestore)` and fully publish/verify that backup. Record its exact filename and manifest hash, close the active pool, and retain the same permit through the whole switch. Then:

```text
durably write prepared journal
-> publish candidate directory as new generation, no replace
-> journal candidate_ready
-> atomically replace active marker with new generation
-> journal marker_switched
-> open/verify new DB and sample all attachment hashes
-> journal verified
```

If post-switch validation fails, close the new handle, validate the unchanged old generation, atomically replace marker back, reopen old DB, and write `rolled_back`. Never delete either generation during this process. No nested backup/write-gate acquisition is allowed, and no ordinary write can occur between the pre-restore snapshot and marker commit.

- [ ] **Step 4: Implement the UI confirmation and emergency boundary**

Normal restore shows the backup date/kind and warns that current state will first be backed up. If the current DB is too damaged to create `pre_restore`, emergency restore is available only after the candidate is completely verified, space is sufficient, and the user checks a second explicit data-loss acknowledgement. Its first journal write must set `pre_restore_receipt: null` and `emergency_without_pre_restore: true`; normal restore records the opposite invariant. Candidate verification failure never exposes the emergency confirm button.

Credential status before and after restore must remain identical.

- [ ] **Step 5: Verify and commit**

```powershell
cargo test --manifest-path src-tauri/Cargo.toml --test restore_state_machine
pnpm test:run src/features/backup/components/RestoreConfirmDialog.test.tsx
pnpm verify
git add src-tauri/src/generation/restore_journal.rs contracts/fixtures/artifact/restore-journal-v1.json src-tauri/src/services/restore src-tauri/src/commands/restore.rs src-tauri/tests/restore_state_machine.rs src-tauri/src/generation/startup.rs src-tauri/src/state.rs src-tauri/src/commands/mod.rs src-tauri/src/lib.rs src/shared/contracts/restore.ts src/features/backup/api/restore.ts src/features/backup/components/RestoreConfirmDialog.tsx src/features/backup/components/RestoreConfirmDialog.test.tsx src/features/backup/components/BackupRestorePanel.tsx
git diff --cached --check
git commit -m "feat: restore through journaled generation switching"
```

### Task 4: Reconcile Every Crash Boundary and Complete Read-Only Recovery

**Files:**

- Create: `src-tauri/tests/restore_crash_matrix.rs`
- Create: `src-tauri/tests/backup_capacity.rs`
- Create: `src/features/backup/pages/RecoveryScreen.tsx`
- Create: `src/features/backup/pages/RecoveryScreen.test.tsx`
- Modify: `src-tauri/src/services/restore/reconcile.rs`
- Modify: `src-tauri/src/generation/startup.rs`
- Modify: `src-tauri/src/commands/restore.rs`
- Modify: `src/features/settings/pages/RecoveryRequiredPage.tsx`
- Modify: `docs/superpowers/plans/2026-07-31-exhibition-note-core-mvp-index.md`

**Interfaces:**

```rust
pub enum StartupDisposition {
    Ready(GenerationLayout),
    FirstRunCreated(GenerationLayout),
    NeedsReadOnlyRecovery(RecoveryReason),
    NeedsGenerationChoice(Vec<RecoveryCandidate>),
}

pub async fn bootstrap_status(
    state: State<'_, AppState>,
) -> Result<StartupDispositionDto, CommandErrorDto>;

pub async fn list_recovery_candidates(
    state: State<'_, AppState>,
) -> Result<Vec<RecoveryCandidateDto>, CommandErrorDto>;

pub async fn activate_recovery_candidate(
    state: State<'_, AppState>,
    candidate_id: Uuid,
    use_new_generation_acknowledged: bool,
) -> Result<StartupDispositionDto, CommandErrorDto>;
```

- [ ] **Step 1: Create the process-termination matrix**

Inject termination before/after each durable boundary:

```text
prepared journal
candidate directory publish
candidate_ready journal
active marker replace
marker_switched journal
new generation verify
rollback marker replace
verified journal
next successful startup cleanup
```

Restart a fresh process for each fixture. It must choose a complete verified old/new generation according to the spec or enter read-only recovery; it must never invent an empty database.

```powershell
cargo test --manifest-path src-tauri/Cargo.toml --test restore_crash_matrix
```

Expected: fail because crash reconciliation is not implemented.

- [ ] **Step 2: Implement the exact startup reconciliation table**

Implement and fixture-test the complete `active marker target × journal state` table below. “Verify receipt” means validate `pre_restore_receipt` for normal flow, or validate the journal's explicit emergency flag for emergency flow.

| Journal state | Marker = old | Marker = new | Marker missing/invalid |
|---|---|---|---|
| `prepared` | verify/use old; quarantine operation staging | impossible ordering: verify both and enter read-only recovery | verify old; repair only after explicit recovery confirmation |
| `candidate_ready` | verify/use old; quarantine the unactivated candidate | legitimate crash after marker replace: verify new + receipt; finish `marker_switched -> verified`, else rollback to verified old | verify both; prefer verified old with confirmation; if only new is valid require explicit generation choice |
| `marker_switched` | legitimate crash after rollback marker replace: verify old and finish `rolled_back` | verify new + receipt; finish `verified`, or rollback to verified old | verify both and require explicit generation choice; never guess |
| `verified` | inconsistent/corrupt history: read-only recovery | verify new + receipt, then finish next-start cleanup | verify both; only a user-confirmed verified new candidate may repair the marker |
| `rolled_back` | verify old, quarantine candidate | inconsistent/corrupt history: read-only recovery | verify old; repair only after explicit recovery confirmation |

A valid marker with no journal opens normally. A missing/invalid marker with no journal enters read-only recovery. A damaged, unknown-version, invariant-breaking, or out-of-root journal enters read-only recovery even when a marker appears plausible. The test matrix must explicitly include marker=new with `candidate_ready` and marker=old with `marker_switched`, the two states produced when power fails between marker replacement and the next journal replacement.

Old generation cleanup after the next successful startup uses a database/attachment inventory and removes explicit files one by one, then non-recursively removes empty directories. Candidate/failed generation files first move individually to quarantine and remain 30 days.

- [ ] **Step 3: Prove capacity-edge self-restoration**

Generate the maximum supported manifest/count/size using sparse/fake budget adapters, create an own-format backup, validate it through the same recovery verifier, and restore it. Also test one byte/item beyond each limit is rejected before formal state changes.

- [ ] **Step 4: Finish the read-only recovery UI**

The UI lists only fully verified backup/generation candidates with IDs, dates, Schema versions, and validation results. It never auto-selects an ambiguous candidate. Ordinary exhibition write routes remain unmounted until `bootstrap_status.mode === "ready"`.

- [ ] **Step 5: Run native backup/restore acceptance and commit**

Create data, create a manual backup, edit/delete records, restore, and verify the snapshot state. Force a switch failure and verify automatic rollback. Then restart once more and verify journal completion. Confirm the DeepSeek credential status is unchanged throughout.

```powershell
cargo test --manifest-path src-tauri/Cargo.toml --test backup_artifact --test backup_scheduler --test backup_retention --test migration_backup --test restore_state_machine --test restore_crash_matrix --test backup_capacity
pnpm test:run src/features/backup
pnpm verify
pnpm tauri build --debug
```

```powershell
git add src-tauri/tests/restore_crash_matrix.rs src-tauri/tests/backup_capacity.rs src-tauri/src/services/restore/reconcile.rs src-tauri/src/generation/startup.rs src-tauri/src/commands/restore.rs src/features/backup/pages/RecoveryScreen.tsx src/features/backup/pages/RecoveryScreen.test.tsx src/features/settings/pages/RecoveryRequiredPage.tsx docs/superpowers/plans/2026-07-31-exhibition-note-core-mvp-index.md
git diff --cached --check
git commit -m "test: verify crash-safe backup recovery"
```

## Plan Acceptance Criteria

- [ ] Manual and automatic backups contain a verified VACUUM snapshot and exactly the SQLite-referenced attachments, never WAL/SHM.
- [ ] Own backups use STORE, pass the recovery validator before publication, and contain no deleted sentinel bytes.
- [ ] Startup/30-minute/resume checks schedule one automatic backup after 24 hours without duplicate jobs.
- [ ] Retention keeps 7 daily + 4 weekly, 3 per safety kind, and all manual backups; deletion is one explicit file at a time.
- [ ] Every non-initial migration has a real verified pre-migration backup path and stops if backup fails.
- [ ] Normal restore creates a pre-restore backup, switches whole generations through the five-state journal, and rolls back safely.
- [ ] Every injected termination either reopens a complete verified generation or enters read-only recovery; no empty database is silently created.
- [ ] Emergency restore requires a verified candidate and second user acknowledgement; credentials remain unchanged.
- [ ] Backup/data directory warnings, list, verify, create, delete, and restore UI are usable.
