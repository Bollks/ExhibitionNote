# ExhibitionNote Import Export Packaging and Release Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** 交付 JSON、CSV 和保留图片的完整数据包往返，随后生成并审计个人使用的 Windows NSIS 安装包，完成桌面、重启、升级、恢复与离线核心功能验收。

**Architecture:** Rust 原生文件对话框选择输入/全新输出目标，导入器把数据解析为有 SHA 和耐久 inventory 的非正式 session，先分页预览重复/冲突/错误，再经用户确认取得一个 `DataWritePermit`，在同一 permit 下重验、创建 `pre_import` 并单事务提交。完整数据包复用备份的 VACUUM/manifest/STORE/验证器，但采用合并导入而非 generation 替换。最终发布为每次构建创建独立输出根，并用资源/模块清单与唯一 secret sentinel 证明安装包不夹带用户或禁用资源。

**Tech Stack:** Rust serde/csv 1.4/zip 8.6、Tauri dialog 2.7.2、React import preview、WebdriverIO 9.27.1 + `@wdio/tauri-service` 1.2.0 + tauri-driver 2.0.6、NSIS current-user bundle、PowerShell release audit。

## Global Constraints

- API Key 永不进入 JSON、CSV、完整数据包、备份、日志或安装包。
- 任何模型/OCR/导入解析结果都必须预览并由用户确认；导入不能自动覆盖现有 UUID，也不能只提交一部分有效记录。
- 导入正式写入前必须成功创建并验证 `pre_import` 备份。
- 导出目标必须是用户通过原生对话框选择的全新文件；存在的目标不覆盖，要求用户重新选择。
- 纯 JSON/CSV 不创建缺少二进制文件的附件行；保留图片必须使用完整数据包。
- 备份包与完整数据包按 `artifact_kind` 严格路由，不能混用“覆盖恢复”和“合并导入”。
- 发布只构建到本机，不上传 GitHub 或发布站点。未签名个人构建必须明确标注未签名。
- 自动测试使用独立数据根，不提供生产“清空所有数据”命令，也不执行递归删除。

---

### Task 1: Implement Previewed JSON Export and Transactional Import

**Files:**

- Create: `src-tauri/src/transfer/mod.rs`
- Create: `src-tauri/src/transfer/types.rs`
- Create: `src-tauri/src/transfer/normalize.rs`
- Create: `src-tauri/src/transfer/session.rs`
- Create: `src-tauri/src/transfer/json.rs`
- Create: `src-tauri/src/transfer/import_service.rs`
- Create: `src-tauri/src/transfer/export_service.rs`
- Create: `src-tauri/src/commands/transfer.rs`
- Create: `src-tauri/tests/json_transfer.rs`
- Create: `src-tauri/tests/import_conflicts.rs`
- Create: `contracts/fixtures/transfer/json-export-v1.json`
- Create: `contracts/fixtures/transfer/import-session-v1.json`
- Create: `src/shared/contracts/transfer.ts`
- Create: `src/features/transfer/api/transfer.ts`
- Create: `src/features/transfer/components/ImportExportPanel.tsx`
- Create: `src/features/transfer/components/ImportPreviewDialog.tsx`
- Create: `src/features/transfer/components/ImportPreviewDialog.test.tsx`
- Modify: `src-tauri/Cargo.toml`
- Modify: `src-tauri/src/lib.rs`
- Modify: `src-tauri/src/state.rs`
- Modify: `src-tauri/src/commands/mod.rs`
- Modify: `src/features/settings/pages/SettingsPage.tsx`

**Interfaces:**

```rust
#[derive(Serialize, Deserialize)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub struct JsonExportV1 {
    pub format_version: u32,
    pub exported_at_ms: i64,
    pub exhibitions: Vec<TransferExhibitionV1>,
    pub attachment_metadata: Vec<TransferAttachmentMetadataV1>,
    pub settings: BTreeMap<String, serde_json::Value>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ImportKind { Json, Csv, PortableExport }

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ConflictAction { Skip, ImportAsCopy }

pub async fn preview_import(
    app: AppHandle,
    state: State<'_, AppState>,
    kind: ImportKind,
) -> Result<Option<ImportSessionSummaryDto>, CommandErrorDto>;

pub async fn import_preview_page(
    state: State<'_, AppState>,
    request: ImportPreviewPageRequestDto,
) -> Result<ImportPreviewPageDto, CommandErrorDto>;

pub async fn commit_import(
    state: State<'_, AppState>,
    request: CommitImportRequestDto,
) -> Result<ImportCommitResultDto, CommandErrorDto>;

pub async fn cancel_import(
    state: State<'_, AppState>,
    session_id: Uuid,
) -> Result<(), CommandErrorDto>;

pub async fn export_json(
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<Option<ExportResultDto>, CommandErrorDto>;
```

- [ ] **Step 1: Write strict JSON format and size-limit tests first**

Test exact format version, strict snake_case on-disk keys, byte-exact golden round trip, unknown top-level keys, duplicate JSON object keys, more than 128 nesting levels, file at 100 MiB/plus one, 100,000/100,001 records, and text at 1 MiB/plus one. `serde_json`'s default duplicate-key behavior is insufficient; implement a duplicate-detecting visitor. Tauri DTO fields remain camelCase; `ImportKind` wire values are exactly `json`, `csv`, and `portableExport`.

Allowed exported settings are only:

```text
default_time_zone
deepseek_model
backup_policy
```

Explicitly assert API Key, credential status, backup runtime state, and machine-specific OCR benchmark result are absent.

```powershell
cargo test --manifest-path src-tauri/Cargo.toml --test json_transfer --test import_conflicts
```

Expected: fail because strict transfer parsing and preview sessions do not exist.

- [ ] **Step 2: Implement native dialog selection and immutable import sessions**

Add exact `tauri-plugin-dialog = 2.7.2` and register it after single-instance. The Rust command opens the file dialog itself; the frontend never supplies an arbitrary path. Copy the selected source to a unique staging file with `create_new`, flush/reopen/hash it, and store only an opaque session UUID in the UI.

The session records source SHA-256, normalized records, target revisions seen during preview, attachment warnings, settings choices, and a strict snake_case on-disk staging inventory with a byte-exact golden fixture. Cancel removes only this session's explicit files. After the database has safely opened and passed Schema/integrity/foreign-key checks, startup scans direct non-reparse session inventories whose IDs are absent from the live registry, moves each listed regular file individually into a unique 30-day quarantine directory, and never trusts an unlisted path. A crash-left 2 GiB portable staging session therefore cannot become permanent invisible data.

- [ ] **Step 3: Write the duplicate/conflict/stale-preview matrix**

Definitions:

```text
duplicate: same UUID and all normalized importable fields equal -> skip
conflict: same UUID, at least one normalized field differs -> default skip
copy: user explicitly selects import_as_copy -> new UUID and current audit values
no UUID: new UUID; possible-duplicate warning by normalized name/startDate/venue only
```

Normalization is sorted object keys, Unicode NFC, LF newlines, trim on single-line fields, canonical ISO dates, and stable attachment hash order. `null` and empty string remain different; `originalText`/`notes` retain internal whitespace.

After preview, mutate a target revision or staged source bytes and require `import_preview_stale` before backup or write.

- [ ] **Step 4: Implement confirmed pre-backup and single-transaction commit**

Any invalid record disables commit. On user confirmation, first acquire one `DataWritePermit`; while holding it, reopen/hash every staged source named in the session inventory, revalidate the session hash and all target revisions, call `create_verified_with_permit(&permit, PreImport)`, then retain the same permit through the one SQLite transaction commit. This ordering closes both the preview TOCTOU gap and the pre-backup→import write gap without nested locking. JSON preserves UUID, original `created_via`, audit times, and revision for a non-conflicting supported-format record; a copy gets new UUID/current times/revision 1 and `created_via=json_import`.

JSON attachment metadata produces only `图片未包含，请使用完整数据包` warnings; do not insert attachment rows. Non-sensitive settings import only when the user separately checks that option.

- [ ] **Step 5: Implement durable JSON export**

The Rust command opens a save dialog with a timestamped default name, requires a nonexistent target, writes canonical UTF-8 JSON to a unique sibling temp file, closes/flushes/reopens/parses it, then publishes with no-replace rename. Streamed output is capped at exactly 100 MiB: if the temp reaches 100 MiB plus one byte, close it, remove that one explicit temp file, return `transfer_too_large_use_portable`, and leave the chosen final path nonexistent. Tests prove a self-produced 100 MiB file reimports and plus one byte is never published. It returns only display filename, byte count, record count, and SHA-256.

- [ ] **Step 6: Add paged preview UI and commit**

Display counts and pages for `新增`, `重复`, `冲突`, `可能重复`, `错误`, and `缺少图片`. Conflict default is `跳过`; only `作为副本导入` is offered, never overwrite. Closing dialog calls cancel; no formal data changes before `确认导入`.

```powershell
cargo test --manifest-path src-tauri/Cargo.toml --test json_transfer --test import_conflicts
pnpm test:run src/features/transfer/components/ImportPreviewDialog.test.tsx
pnpm verify
git add src-tauri/src/transfer src-tauri/src/commands/transfer.rs src-tauri/tests/json_transfer.rs src-tauri/tests/import_conflicts.rs contracts/fixtures/transfer/json-export-v1.json contracts/fixtures/transfer/import-session-v1.json src-tauri/Cargo.toml src-tauri/Cargo.lock src-tauri/src/lib.rs src-tauri/src/state.rs src-tauri/src/commands/mod.rs src/shared/contracts/transfer.ts src/features/transfer src/features/settings/pages/SettingsPage.tsx
git diff --cached --check
git commit -m "feat: add previewed JSON import and export"
```

### Task 2: Add Formula-Safe UTF-8 CSV Round Trips

**Files:**

- Create: `src-tauri/src/transfer/csv.rs`
- Create: `src-tauri/tests/csv_transfer.rs`
- Modify: `src-tauri/src/transfer/import_service.rs`
- Modify: `src-tauri/src/transfer/export_service.rs`
- Modify: `src-tauri/src/commands/transfer.rs`
- Modify: `src/features/transfer/api/transfer.ts`
- Modify: `src/features/transfer/components/ImportExportPanel.tsx`

**Interfaces:**

```rust
pub async fn export_csv(
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<Option<ExportResultDto>, CommandErrorDto>;
```

Fixed columns, in order:

```text
__format_version,id,name,date_kind,start_date,end_date_inclusive,time_zone,
venue_name,address,opening_hours_text,ticket_price_text,original_text,
source_url,notes,created_via,lifecycle_status,archived_at_ms,
extraction_model,extraction_schema_version,confirmed_at_ms,revision,
created_at_ms,updated_at_ms,__null_fields,__formula_escaped_fields
```

- [ ] **Step 1: Write all CSV quoting and formula cases first**

Test UTF-8 BOM, Chinese, comma, double quote, CR/LF, distinct null/empty optional strings, and each dangerous first effective character `=`, `+`, `-`, `@` with leading Unicode whitespace/control characters. Also test a self-produced CSV at exactly 100 MiB and at plus one byte.

```rust
for dangerous in ["=1+1", " +SUM(A1:A2)", "\t-CMD", "\r@IMPORT"] {
    assert_formula_escaped_round_trip(dangerous);
}
```

```powershell
cargo test --manifest-path src-tauri/Cargo.toml --test csv_transfer
```

Expected: fail because the formula-safe CSV codec does not exist.

- [ ] **Step 2: Implement reversible self-format escaping**

For every string field except internal control columns, ignore leading whitespace/control characters only for detection. If the first effective character is dangerous, prefix one literal apostrophe to the original whole value and list the field name in `__formula_escaped_fields` as a JSON string array.

For every nullable field, `__null_fields` is a sorted duplicate-free JSON string array of allowlisted column names. A listed field must have an empty CSV cell and imports as null; an unlisted empty cell remains an actual empty string where the domain permits one. Invalid, duplicate, non-null-cell, or unknown field entries reject the row. This preserves the JSON conflict rule that null and empty string differ.

Import removes exactly one leading apostrophe only when all hold: `__format_version=1`, field is allowlisted, list has no duplicates, and value actually begins with an apostrophe. External values with an original apostrophe and no valid list remain unchanged. Invalid or forged lists reject the row.

- [ ] **Step 3: Reuse preview/backups with CSV-specific audit semantics**

Rows with a stable UUID participate in duplicate/conflict detection. A CSV record newly inserted into the current DB keeps its valid UUID but gets `created_via=csv_import`, current confirmed/created/updated times, and revision 1; imported copies also get new UUID/current audit values. `__null_fields` controls nullable empty cells; `original_text` empty remains empty and can never appear in that list.

CSV export uses the same streaming 100 MiB ceiling as JSON. At plus one byte it closes and removes only the explicit sibling temp, returns `transfer_too_large_use_portable`, and never publishes the final target. The exact-limit self-produced CSV must pass the same importer.

- [ ] **Step 4: Verify and commit**

```powershell
cargo test --manifest-path src-tauri/Cargo.toml --test csv_transfer --test import_conflicts
pnpm test:run src/features/transfer
git add src-tauri/src/transfer/csv.rs src-tauri/src/transfer/import_service.rs src-tauri/src/transfer/export_service.rs src-tauri/src/commands/transfer.rs src-tauri/tests/csv_transfer.rs src/features/transfer/api/transfer.ts src/features/transfer/components/ImportExportPanel.tsx
git diff --cached --check
git commit -m "feat: add formula-safe CSV round trips"
```

### Task 3: Export and Merge Hardened Portable Data Packages

**Files:**

- Create: `src-tauri/src/transfer/portable.rs`
- Create: `src-tauri/tests/portable_transfer.rs`
- Modify: `src-tauri/src/artifact/archive.rs`
- Modify: `src-tauri/tests/archive_security.rs`
- Modify: `src-tauri/src/transfer/import_service.rs`
- Modify: `src-tauri/src/transfer/export_service.rs`
- Modify: `src-tauri/src/commands/transfer.rs`
- Modify: `src/features/transfer/api/transfer.ts`
- Modify: `src/features/transfer/components/ImportExportPanel.tsx`

**Interfaces:**

```rust
pub async fn export_portable(
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<Option<ExportResultDto>, CommandErrorDto>;

pub fn read_portable_dataset(artifact: &VerifiedArtifact)
    -> Result<PreparedPortableImport, TransferError>;
```

- [ ] **Step 1: Write artifact-kind and allowlisted-database tests**

A backup sent to import returns `use_restore_for_backup`; a portable export sent to restore returns `use_import_for_portable_export`. Portable import opens snapshot SQLite read-only with `query_only=ON` and reads only `exhibitions`, `exhibition_attachments`, and the three non-sensitive settings keys; an extra table with a sentinel must be ignored.

```powershell
cargo test --manifest-path src-tauri/Cargo.toml --test portable_transfer
```

Expected: fail because portable export routing and allowlisted snapshot reading do not exist.

- [ ] **Step 2: Reuse the verified snapshot/attachment staging for export**

Acquire one `DataWritePermit`, create the same verified `VACUUM INTO` snapshot and attachment staging under that permit, then build/validate/publish the STORE ZIP before releasing it. Use `artifact_kind=portable_export` and no `backup_kind`. Validate with the import policy before publishing to a new user-selected target. API Key and Credential Manager are outside the snapshot flow.

- [ ] **Step 3: Harden external ZIP import at actual-byte boundaries**

Extend tests for `../x`, `a/../x`, `/x`, `C:/x`, UNC, backslash, symlink attributes, reparse points, duplicate/case-conflicting destinations, 10,001 entries, 512 MiB+1 entry, 2 GiB+1 total, and ratio 1,000:1+epsilon. Own exports must be STORE; external import may use STORE or DEFLATE but still obeys actual streamed limits.

- [ ] **Step 4: Implement merge/copy attachment semantics**

Portable import enters the same preview session and never replaces active generation. Preview compares each attachment UUID, direct relative path, and SHA-256 against both the target database and target filesystem: identical UUID/path/hash can be part of a duplicate; an existing UUID or path with a different hash is a conflict; a missing file for existing metadata is an error. A preserved non-conflict is selectable only when every target attachment identity/path is new. `作为副本导入` computes and displays a complete one-time remap for the Exhibition UUID and every attachment UUID/filename before confirmation; no collision is deferred to `create_new` during commit.

Commit follows Task 1's exact order: acquire one permit, revalidate staged bytes/target revisions/attachment paths, then calculate the final merged capacity from the resolved skip/copy/remap set before creating `pre_import`. The capacity check uses a non-formal scratch SQLite copy to apply the planned rows and measure its compacted database bytes, then combines the current verified attachment inventory with only the new remapped files. Reject the whole import unless the result remains at database ≤512 MiB, attachments ≤9,998, each attachment ≤25 MiB, database plus attachments ≤2 GiB, and artifact entries ≤10,000. Tests cover each exact limit and plus one, and assert no backup or formal file exists after rejection. Only then create `pre_import` with the same permit, publish verified WebP files to new formal paths, and insert business/metadata rows in one transaction before releasing the permit. On failure, clean only this operation's explicit new files; a crash leaves them for the already-defined orphan quarantine.

- [ ] **Step 5: Prove round trip and commit**

```powershell
cargo test --manifest-path src-tauri/Cargo.toml --test portable_transfer --test archive_security --test import_conflicts
pnpm test:run src/features/transfer
pnpm verify
git add src-tauri/src/transfer/portable.rs src-tauri/src/artifact/archive.rs src-tauri/src/transfer/import_service.rs src-tauri/src/transfer/export_service.rs src-tauri/src/commands/transfer.rs src-tauri/tests/portable_transfer.rs src-tauri/tests/archive_security.rs src/features/transfer/api/transfer.ts src/features/transfer/components/ImportExportPanel.tsx
git diff --cached --check
git commit -m "feat: add hardened portable data packages"
```

### Task 4: Harden the Personal Windows NSIS Release and Audit Its Contents

**Files:**

- Create: `scripts/build-windows.ps1`
- Create: `scripts/audit-release.ps1`
- Create: `scripts/test-audit-release.ps1`
- Create: `tests/fixtures/release-audit/unsafe/.env`
- Create: `tests/fixtures/release-audit/unsafe/user.sqlite3`
- Create: `docs/testing/windows-release-checklist.md`
- Modify: `src-tauri/tauri.conf.json`
- Modify: `src-tauri/capabilities/default.json`
- Modify: `src-tauri/Cargo.toml`
- Modify: `package.json`

**Interfaces:**

- Product/identifier: `ExhibitionNote` / `app.exhibitionnote.desktop`
- Bundle: one x64 NSIS current-user installer
- WebView2 mode: `embedBootstrapper`; installation requires network only when a compatible Evergreen runtime is absent/outdated. “Core works offline” is tested after installation completes.
- Release scripts: `pnpm build:windows`, `pnpm audit:release`

- [ ] **Step 1: Write the release audit as failing tests of a fake bundle**

The fake inventory first fails on forbidden relative paths: `.env`, standalone `.sqlite`/`.sqlite3`/`.db` data files, backup/export artifacts, fixture/corpus/test directories, and source maps. It scans only declared text/resource inputs and the installer for one unique test API-key sentinel and its SHA-256; it never treats ordinary words or extensions embedded inside EXE/JS strings (`backup`, `.sqlite3`, `PP-OCR`) as failures.

For the base variant, the audit parses the Vite emitted module graph and resource inventory from Plan 05 and rejects reachable PaddleOCR/OpenCV/ORT/OCR Worker module IDs plus every locked OCR asset path/hash. For an enabled OCR variant, it requires the exact release-report reachability inventory and hashes. This manifest-based rule is primary; compressed/renamed code cannot pass merely because a readable package string disappeared.

It requires read-only exact access to root `pnpm-lock.yaml`, `src-tauri/Cargo.lock`, the caller-supplied build inventory, its Vite manifests, and exactly one NSIS installer inside that inventory's resolved per-run root, then calculates installer SHA-256. Test mode may additionally read only the two explicit unsafe fixture files. It never recursively scans any other repository/user path and never deletes or modifies inspected files.

`test-audit-release.ps1` invokes the audit against the fixed unsafe fixture and fails unless both forbidden files are reported without being modified. Run it before implementing the audit:

```powershell
powershell -NoProfile -ExecutionPolicy Bypass -File scripts/test-audit-release.ps1
```

Expected: fail because `audit-release.ps1` does not yet enforce the release policy.

- [ ] **Step 2: Configure a current-user personal release**

Use:

```json
{
  "bundle": {
    "targets": ["nsis"],
    "windows": {
      "webviewInstallMode": { "type": "embedBootstrapper" },
      "nsis": { "installMode": "currentUser" }
    }
  }
}
```

Set Rust release profile:

```toml
[profile.release]
lto = true
codegen-units = 1
strip = true
panic = "abort"
```

Capabilities list only commands actually used by the main window; no shell, arbitrary filesystem, arbitrary HTTP, or clipboard plugin permission. User data is outside the installed binary directory and uninstall must leave it in place.

`scripts/build-windows.ps1 -Variant base|ocr` creates a fresh `artifacts/builds/<uuid>/<variant>/` and never clears or reuses an old root. It writes a generated merge config there, sets a unique Vite outDir and `CARGO_TARGET_DIR`, fixes target `x86_64-pc-windows-msvc`, and makes Tauri write this run's frontend, binary, bundle, module graph, resource inventory, and final `release-inventory.json` under that root. Base and OCR can never overwrite/mix each other; the audit accepts only the explicit inventory returned by this invocation.

- [ ] **Step 3: Add exact build scripts and run the base audit**

```json
{
  "scripts": {
    "build:windows": "powershell -NoProfile -ExecutionPolicy Bypass -File scripts/build-windows.ps1 -Variant base",
    "build:windows:ocr": "powershell -NoProfile -ExecutionPolicy Bypass -File scripts/build-windows.ps1 -Variant ocr",
    "audit:release": "powershell -NoProfile -ExecutionPolicy Bypass -File scripts/audit-release.ps1 -InventoryPath artifacts/builds/current-base-inventory.json"
  }
}
```

```powershell
pnpm verify
pnpm build:windows
pnpm audit:release
```

The base invocation writes a small current-inventory pointer containing only the resolved per-run inventory path; it never copies build payloads into a shared directory. If the OCR gate is enabled, run `pnpm build:windows:ocr`, audit that explicit inventory, and recompute the report's exact OCR reachability sum against 83,886,080 bytes. If disabled, no OCR installer is built.

- [ ] **Step 4: Document unsigned status and commit**

The checklist says this is a local personal, unsigned installer; Windows may show an unknown-publisher warning. Do not claim signing or trusted publication.

```powershell
git add scripts/build-windows.ps1 scripts/audit-release.ps1 scripts/test-audit-release.ps1 tests/fixtures/release-audit docs/testing/windows-release-checklist.md src-tauri/tauri.conf.json src-tauri/capabilities/default.json src-tauri/Cargo.toml package.json
git diff --cached --check
git commit -m "build: harden personal Windows NSIS release"
```

### Task 5: Run Native Desktop, Upgrade, Restart, and Recovery Acceptance

**Files:**

- Create: `e2e/wdio.conf.ts`
- Create: `e2e/specs/core-flow.e2e.ts`
- Create: `e2e/specs/backup-restore.e2e.ts`
- Create: `e2e/specs/transfer.e2e.ts`
- Create: `e2e/support/appDriver.ts`
- Create: `e2e/support/deepseekMock.ts`
- Create: `src-tauri/src/e2e_support.rs`
- Create: `src-tauri/src/bin/e2e_fixture.rs`
- Create: `scripts/run-e2e-windows.ps1`
- Create: `scripts/run-installer-smoke.ps1`
- Modify: `scripts/prepare-ocr-webdriver.mjs`
- Create: `tests/windows/InstallUpgrade.Tests.ps1`
- Modify: `src-tauri/Cargo.toml`
- Modify: `src-tauri/src/app_paths.rs`
- Modify: `src-tauri/src/services/deepseek/client.rs`
- Modify: `package.json`
- Modify: `pnpm-lock.yaml`
- Modify: `docs/testing/windows-release-checklist.md`
- Modify: `docs/superpowers/plans/2026-07-31-exhibition-note-core-mvp-index.md`

**Interfaces:**

```rust
#[cfg(all(feature = "e2e", not(debug_assertions)))]
compile_error!("e2e support must never be compiled into a release build");
```

- [ ] **Step 1: Install and configure the native Tauri driver stack**

```powershell
pnpm add -D --save-exact webdriverio@9.27.1 @wdio/cli@9.27.1 @wdio/local-runner@9.27.1 @wdio/mocha-framework@9.27.1 @wdio/spec-reporter@9.27.1 @wdio/globals@9.27.1 @wdio/tauri-service@1.2.0 tsx@4.23.1 @types/mocha@10.0.10
cargo install tauri-driver --version '=2.0.6' --locked
tauri-driver --version
```

Use the same `@wdio/tauri-service` official provider and driver-preparation code as Plan 05; do not add an embedded WDIO plugin to the app. Preparation dynamically matches EdgeDriver to the current WebView2 runtime and verifies `tauri-driver 2.0.6`. The debug-only feature may read `EXHIBITION_NOTE_E2E_ROOT` and `EXHIBITION_NOTE_E2E_DEEPSEEK_BASE_URL`; production builds keep Tauri app-local-data and the official DeepSeek URL. Each run uses a new UUID root and never touches personal data. Test scripts print the exact isolated root and do not recursively delete it.

`run-e2e-windows.ps1` fixes driver port 4444, builds `debug + feature=e2e` for `x86_64-pc-windows-msvc` into a unique `CARGO_TARGET_DIR`, passes the exact resulting `exhibition-note.exe` to WDIO, starts the local DeepSeek mock on an OS-assigned loopback port recorded in the run inventory, and tracks every child PID. Normal completion stops only those tracked processes; a remaining PID fails the test and the script never issues a global Edge/WebView2 kill.

Add exact local runner scripts and the debug-only Cargo feature:

```json
{
  "scripts": {
    "test:e2e:windows": "powershell -NoProfile -ExecutionPolicy Bypass -File scripts/run-e2e-windows.ps1",
    "test:installer:windows": "powershell -NoProfile -ExecutionPolicy Bypass -File scripts/run-installer-smoke.ps1"
  }
}
```

```toml
[features]
e2e = []
```

- [ ] **Step 2: Write and run the full desktop journeys**

Required journeys:

```text
text -> mock DeepSeek candidate -> DB unchanged -> user confirm -> list/calendar
fully manual entry with network disabled
app exit/restart -> data remains
manual backup -> edit/delete -> restore -> snapshot state returns
JSON/CSV/portable export -> new isolated root -> preview/confirm import -> round-trip
duplicate/conflict/copy/formula/ZIP kind and traversal errors
read-only recovery mode blocks business writes
second process focuses first and does not open a second writer
```

If OCR release is disabled, assert the image entry and OCR assets are absent. If enabled, add image → local OCR → corrected text → mock DeepSeek → confirm → restart attachment persistence, with network blocked during OCR initialization.

- [ ] **Step 3: Exercise install, reboot, uninstall, and reinstall on clean Windows 11 x64**

The smoke script installs the current-user NSIS package, starts it without Node/Rust/SQLite installed, and records the app data path. Because this release uses `embedBootstrapper`, the installation step must have network if the VM lacks a compatible WebView2 runtime; after installation, disconnect network for the core-function proof. Manually or in the test VM:

```text
set Windows zone to Pacific Standard Time
create an Asia/Shanghai exhibition and verify dates/status
restart Windows and verify data remains
uninstall and verify user data remains
reinstall and verify original data opens
```

No test deletes the personal data directory.

- [ ] **Step 4: Exercise the guarded migration coordinator without inventing a production migration**

The first release has only `0001_initial`, so installer acceptance here is correctly named same-Schema uninstall/reinstall, not a real cross-version migration. Under `feature=e2e`, `e2e_fixture` injects a test-only migration registry and an older test Schema into the isolated root; no meaningless `0002` is added to production. Starting the debug test build must acquire one permit, publish/verify `pre_migration`, migrate, and retain records/attachments. Inject a failure before commit and require transaction rollback, valid old marker, recoverable pre-migration backup, and explicit recovery mode—not an empty database. When a real production `0002` exists, add a separate installed-version upgrade fixture then.

- [ ] **Step 5: Run final audit and record evidence**

```powershell
pnpm test:e2e:windows
pnpm build:windows
pnpm audit:release
pnpm test:installer:windows
pnpm verify
git status --short
```

Record Windows build, WebView2 version, app version, base/OCR variant, installer SHA-256, test date, and pass/fail evidence in the checklist. Search installer, logs, backup, JSON, CSV, and portable exports for a unique test API-key sentinel; all must be absent.

- [ ] **Step 6: Commit final acceptance evidence**

Update every completed checkbox in the index only after fresh successful runs.

```powershell
git add e2e tests/windows src-tauri/src/e2e_support.rs src-tauri/src/bin/e2e_fixture.rs src-tauri/src/app_paths.rs src-tauri/src/services/deepseek/client.rs src-tauri/Cargo.toml src-tauri/Cargo.lock scripts/prepare-ocr-webdriver.mjs scripts/run-e2e-windows.ps1 scripts/run-installer-smoke.ps1 package.json pnpm-lock.yaml docs/testing/windows-release-checklist.md docs/superpowers/plans/2026-07-31-exhibition-note-core-mvp-index.md
git diff --cached --check
git commit -m "test: verify Windows install upgrade and local recovery"
```

## Plan Acceptance Criteria

- [ ] JSON import/export uses strict limits, preview, conflict skip/copy, optional non-secret settings, pre-import backup, and one transaction.
- [ ] CSV uses UTF-8 BOM and reversible formula-injection protection while preserving Chinese, quotes, commas, and line breaks.
- [ ] Portable packages preserve verified images, reject backup/portable semantic mixing, and merge rather than replace the current generation.
- [ ] No import writes before confirmation, overwrites an existing record/path, creates attachment metadata without bytes, or commits a valid subset of an invalid batch.
- [ ] The base NSIS installer contains no API Key, user database, backup/export, fixture/corpus, source map, or disabled OCR resource.
- [ ] App data survives app exit, Windows restart, uninstall, reinstall, and supported upgrade.
- [ ] Pre-migration backup and migration-failure recovery work on a test older Schema.
- [ ] Core manual management, calendar, backup, restore, and all transfer formats work without network; only DeepSeek analysis reports offline.
- [ ] A complete Windows acceptance checklist and installer SHA-256 exist, with no GitHub upload.
