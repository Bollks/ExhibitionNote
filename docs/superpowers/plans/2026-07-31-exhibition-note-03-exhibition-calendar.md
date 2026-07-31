# ExhibitionNote Exhibition Management and Calendar Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** 交付完全离线可用的 Exhibition 新增、列表、搜索、详情、编辑、取消、归档和多展览月历闭环，并证明数据重启后仍存在。

**Architecture:** Rust 领域层对 Exhibition 做最终校验，Repository 在 SQLite 中使用乐观锁和 keyset 分页，Tauri commands 是唯一写入口。React 以 Zod 做即时反馈，使用纯日期/记录 IANA 时区计算派生状态，并把包含式展期转换为 FullCalendar 排他结束边界。

**Tech Stack:** Rust/rusqlite/chrono-tz/url、React Hook Form 7.83、Zod 4.4、temporal-polyfill 1.0.2、FullCalendar React/Core 7.0.2、Vitest/Testing Library。

## Global Constraints

- 本计划只实现 Exhibition；不得创建 VisitPlan 或任何实际参观日期字段，不生成 `.ics`，不接入 Outlook。
- 日期是 `YYYY-MM-DD` 纯日期，数据库结束日包含在展期内；FullCalendar 的 `end` 必须加一天成为排他边界。
- 派生状态不持久化，必须按每条记录的 IANA 时区从当前 UTC 时刻计算，不能依赖 Windows 当前时区。
- 新建默认 `active`、未归档、`revision=1`。DeepSeek 不能决定取消或归档；本计划也不调用 DeepSeek。
- 所有新建都由用户点击“确认保存”触发。前端双击保护与 Rust 复核缺一不可。
- `sourceImageDraftIds` 在本计划中必须为空；条件 OCR 计划会实现其安全语义。任何非空输入现在都应被 Rust 拒绝。
- 删除逐条记录明确附件路径；当前无图片时仍保留未来兼容的服务边界。不得递归删除目录。

---

### Task 1: Define Mirrored Exhibition and Pure-Date Contracts

**Files:**

- Create: `contracts/fixtures/exhibitions/valid-range.json`
- Create: `contracts/fixtures/exhibitions/valid-single-day.json`
- Create: `contracts/fixtures/exhibitions/valid-unknown.json`
- Create: `contracts/fixtures/exhibitions/invalid-date.json`
- Create: `contracts/fixtures/exhibitions/invalid-time-zone.json`
- Create: `contracts/fixtures/exhibitions/invalid-source-url.json`
- Create: `src/shared/contracts/exhibition.ts`
- Create: `src/shared/contracts/exhibition.test.ts`
- Create: `src/shared/lib/plainDate.ts`
- Create: `src/shared/lib/plainDate.test.ts`
- Create: `src/features/exhibitions/model/derivedStatus.ts`
- Create: `src/features/exhibitions/model/derivedStatus.test.ts`
- Create: `src-tauri/src/domain/exhibition.rs`
- Create: `src-tauri/tests/exhibition_contract.rs`
- Modify: `package.json`
- Modify: `pnpm-lock.yaml`
- Modify: `src-tauri/src/lib.rs`

**Interfaces:**

```ts
export type DateKind = "unknown" | "single_day" | "range";
export type LifecycleStatus = "active" | "cancelled";
export type CreatedVia =
  | "manual"
  | "deepseek_confirmed"
  | "json_import"
  | "csv_import"
  | "package_import";

export type ConfirmedExhibitionInput = {
  name: string;
  dateKind: DateKind;
  startDate: string | null;
  endDateInclusive: string | null;
  timeZone: string;
  venueName: string | null;
  address: string | null;
  openingHoursText: string | null;
  ticketPriceText: string | null;
  originalText: string;
  sourceUrl: string | null;
  notes: string | null;
};

export type CreationProvenance =
  | { kind: "manual" }
  | { kind: "deepseek"; receiptId: string };

export type CreateConfirmedExhibitionRequest = {
  exhibition: ConfirmedExhibitionInput;
  provenance: CreationProvenance;
  sourceImageDraftIds: string[];
};

export type DerivedStatus = "date_unknown" | "upcoming" | "ongoing" | "ended";
```

The Rust command input mirrors the same fields exactly:

```rust
#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ConfirmedExhibitionInputDto {
    pub name: String,
    pub date_kind: DateKind,
    pub start_date: Option<String>,
    pub end_date_inclusive: Option<String>,
    pub time_zone: String,
    pub venue_name: Option<String>,
    pub address: Option<String>,
    pub opening_hours_text: Option<String>,
    pub ticket_price_text: Option<String>,
    pub original_text: String,
    pub source_url: Option<String>,
    pub notes: Option<String>,
}

#[derive(Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", rename_all_fields = "camelCase", deny_unknown_fields)]
pub enum CreationProvenanceDto {
    Manual,
    #[serde(rename = "deepseek")]
    DeepSeek { receipt_id: Uuid },
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CreateConfirmedExhibitionRequestDto {
    pub exhibition: ConfirmedExhibitionInputDto,
    pub provenance: CreationProvenanceDto,
    pub source_image_draft_ids: Vec<Uuid>,
}
```

- [ ] **Step 1: Make the shared fixture contract fail in TypeScript and Rust**

Each valid fixture contains all input fields and an expected acceptance result. Invalid fixtures identify the expected field error. Both runtimes read the same files.

```powershell
pnpm test:run src/shared/contracts/exhibition.test.ts
cargo test --manifest-path src-tauri/Cargo.toml --test exhibition_contract
```

Expected: fail because neither schema exists.

- [ ] **Step 2: Implement strict frontend and authoritative Rust validation**

Zod uses `.strict()`. Rust mirrors fields with `#[serde(rename_all = "camelCase", deny_unknown_fields)]` and enforces:

```text
name: trimmed non-empty, <= 500 Unicode scalar values
venueName/address: null or <= 1,000
openingHoursText/ticketPriceText: null or <= 2,000
notes: null or <= 5,000
originalText: <= 1 MiB as UTF-8 bytes
sourceUrl: null or http/https, <= 2,048
timeZone: chrono_tz::Tz parse succeeds
unknown: both dates null
single_day: both dates equal and valid
range: both valid and end >= start
```

Plan 04's candidate layer permits a null name; `ConfirmedExhibitionInput` never does.

- [ ] **Step 3: Write failing calendar arithmetic and time-zone tests**

```ts
expect(inclusiveEndToExclusive("2028-02-29")).toBe("2028-03-01");
expect(inclusiveEndToExclusive("2026-12-31")).toBe("2027-01-01");

expect(deriveStatus(
  Object.assign({}, exhibition, { timeZone: "Asia/Shanghai" }),
  Date.UTC(2026, 6, 31, 16, 30),
)).not.toBe(deriveStatus(
  Object.assign({}, exhibition, { timeZone: "America/Los_Angeles" }),
  Date.UTC(2026, 6, 31, 16, 30),
));
```

Also test unknown dates, upcoming, opening day, inclusive closing day, and the first instant after the closing day in each record zone.

- [ ] **Step 4: Implement with Temporal, never local `Date` arithmetic**

Install and use the official FullCalendar companion polyfill:

```powershell
pnpm add temporal-polyfill@1.0.2 react-hook-form@7.83.0 @hookform/resolvers@5.5.7
```

```ts
import { Temporal } from "temporal-polyfill";

export function inclusiveEndToExclusive(value: string): string {
  return Temporal.PlainDate.from(value).add({ days: 1 }).toString();
}

export function localDateAt(epochMs: number, timeZone: string): string {
  return Temporal.Instant.fromEpochMilliseconds(epochMs)
    .toZonedDateTimeISO(timeZone)
    .toPlainDate()
    .toString();
}
```

- [ ] **Step 5: Verify and commit**

```powershell
pnpm test:run src/shared/contracts/exhibition.test.ts src/shared/lib/plainDate.test.ts src/features/exhibitions/model/derivedStatus.test.ts
cargo test --manifest-path src-tauri/Cargo.toml --test exhibition_contract
pnpm typecheck
git add contracts/fixtures/exhibitions src/shared/contracts/exhibition.ts src/shared/contracts/exhibition.test.ts src/shared/lib/plainDate.ts src/shared/lib/plainDate.test.ts src/features/exhibitions/model src-tauri/src/domain/exhibition.rs src-tauri/tests/exhibition_contract.rs src-tauri/src/lib.rs package.json pnpm-lock.yaml
git diff --cached --check
git commit -m "feat: define validated Exhibition date contracts"
```

### Task 2: Implement the SQLite Repository, Optimistic Locking, and Commands

**Files:**

- Create: `src-tauri/src/db/exhibition_repository.rs`
- Create: `src-tauri/src/services/exhibitions.rs`
- Create: `src-tauri/src/commands/exhibitions.rs`
- Create: `src-tauri/src/clock.rs`
- Create: `src-tauri/tests/exhibition_repository.rs`
- Create: `src-tauri/tests/exhibition_commands.rs`
- Create: `src/features/exhibitions/api/exhibitions.ts`
- Modify: `src-tauri/src/db/mod.rs`
- Modify: `src-tauri/src/commands/mod.rs`
- Modify: `src-tauri/src/lib.rs`
- Modify: `src-tauri/src/state.rs`

**Interfaces:**

```rust
#[derive(Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ArchiveFilter { Unarchived, Archived, All }

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ExhibitionCursor {
    pub updated_at_ms: i64,
    pub id: Uuid,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ExhibitionListQuery {
    pub search: Option<String>,
    pub archive_filter: ArchiveFilter,
    pub lifecycle_status: Option<LifecycleStatus>,
    pub date_kind: Option<DateKind>,
    pub limit: u32,
    pub cursor: Option<ExhibitionCursor>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CalendarRangeQuery {
    pub start_date: NaiveDate,
    pub end_date_exclusive: NaiveDate,
    pub include_archived: bool,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct UpdateExhibitionRequestDto {
    pub id: Uuid,
    pub expected_revision: u32,
    pub exhibition: ConfirmedExhibitionInputDto,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SetExhibitionLifecycleRequestDto {
    pub id: Uuid,
    pub expected_revision: u32,
    pub lifecycle_status: LifecycleStatus,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SetExhibitionArchivedRequestDto {
    pub id: Uuid,
    pub expected_revision: u32,
    pub archived: bool,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct DeleteExhibitionRequestDto {
    pub id: Uuid,
    pub expected_revision: u32,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DeleteExhibitionResultDto {
    pub cleanup_warning_count: u32,
}

pub async fn create_confirmed_exhibition(
    state: State<'_, AppState>,
    request: CreateConfirmedExhibitionRequestDto,
) -> Result<ExhibitionDto, CommandErrorDto>;

pub async fn get_exhibition(
    state: State<'_, AppState>,
    id: Uuid,
) -> Result<ExhibitionDto, CommandErrorDto>;

pub async fn list_exhibitions(
    state: State<'_, AppState>,
    request: ExhibitionListQuery,
) -> Result<ExhibitionPageDto, CommandErrorDto>;

pub async fn list_calendar_exhibitions(
    state: State<'_, AppState>,
    request: CalendarRangeQuery,
) -> Result<Vec<ExhibitionSummaryDto>, CommandErrorDto>;

pub async fn update_exhibition(
    state: State<'_, AppState>,
    request: UpdateExhibitionRequestDto,
) -> Result<ExhibitionDto, CommandErrorDto>;

pub async fn set_exhibition_lifecycle(
    state: State<'_, AppState>,
    request: SetExhibitionLifecycleRequestDto,
) -> Result<ExhibitionDto, CommandErrorDto>;

pub async fn set_exhibition_archived(
    state: State<'_, AppState>,
    request: SetExhibitionArchivedRequestDto,
) -> Result<ExhibitionDto, CommandErrorDto>;

pub async fn delete_exhibition(
    state: State<'_, AppState>,
    request: DeleteExhibitionRequestDto,
) -> Result<DeleteExhibitionResultDto, CommandErrorDto>;
```

- [ ] **Step 1: Write failing repository persistence and query tests**

Cover create/get after connection reopen; search in name, venue, and address; literal `%`, `_`, and `\`; archived/lifecycle/date filters; keyset pagination ordered by `(updated_at_ms DESC, id DESC)`; and limit rejection outside 1–100.

Calendar overlap must use this semantic condition:

```sql
start_date < :end_date_exclusive
AND end_date_inclusive >= :start_date
```

Test single-day, multi-day, simultaneous, cross-month, cross-year, and exact non-overlap boundaries.

```powershell
cargo test --manifest-path src-tauri/Cargo.toml --test exhibition_repository
```

- [ ] **Step 2: Implement the Repository with parameterized SQL**

Escape search wildcards and use `LIKE ? ESCAPE '\'`. Default list excludes archived records. Every update and delete matches both `id` and `expected_revision`; successful updates increment `revision` and set `updated_at_ms` in the same statement. If zero rows changed, query once to distinguish `not_found` from `revision_conflict`.

- [ ] **Step 3: Write failing command ownership tests**

Use a fake clock and deterministic UUID source. Prove the request cannot set ID, revision, timestamps, cancellation, or archive state. A manual create must produce:

```text
created_via = manual
lifecycle_status = active
archived_at_ms = null
revision = 1
confirmed_at_ms = created_at_ms = updated_at_ms = fake now
extraction_model = null
extraction_schema_version = null
```

`provenance.kind=deepseek` carries only an opaque backend-issued receipt UUID and is reserved but accepted only after Plan 04 installs the in-memory receipt registry and validated consumption path. Until then it returns `feature_not_ready`; the request can never self-assert a model name or schema version. Any non-empty `sourceImageDraftIds` returns `ocr_not_enabled`.

- [ ] **Step 4: Implement service and commands under the write gate**

Read commands do not acquire the gate. Every create/update/state/archive/delete command acquires one `DataWritePermit` before entering a SQLite transaction and keeps it through commit. The service validates Rust DTOs before SQL. Delete first fixes the database-referenced attachment filenames inside the transaction, commits the cascade delete, then asks an injected single-file cleanup service to handle each validated `UUID.webp`; it never receives a directory.

- [ ] **Step 5: Add strict TypeScript command wrappers**

Every wrapper uses `invokeCommand` with a Zod output schema. Expose functions named exactly after the commands in camelCase. Do not add a direct database or filesystem fallback.

- [ ] **Step 6: Verify and commit**

```powershell
cargo test --manifest-path src-tauri/Cargo.toml --test exhibition_repository --test exhibition_commands
pnpm typecheck
pnpm verify
git add src-tauri/src/db/exhibition_repository.rs src-tauri/src/db/mod.rs src-tauri/src/services/exhibitions.rs src-tauri/src/commands/exhibitions.rs src-tauri/src/commands/mod.rs src-tauri/src/clock.rs src-tauri/src/lib.rs src-tauri/src/state.rs src-tauri/tests/exhibition_repository.rs src-tauri/tests/exhibition_commands.rs src/features/exhibitions/api/exhibitions.ts
git diff --cached --check
git commit -m "feat: persist Exhibition records with optimistic locking"
```

### Task 3: Build Manual Create, List, Detail, Edit, Cancel, Archive, and Delete UI

**Files:**

- Create: `src/features/exhibitions/components/ExhibitionFieldsForm.tsx`
- Create: `src/features/exhibitions/components/ExhibitionFieldsForm.test.tsx`
- Create: `src/features/exhibitions/components/ExhibitionStatusBadge.tsx`
- Create: `src/features/exhibitions/pages/ExhibitionListPage.test.tsx`
- Create: `src/features/exhibitions/pages/ExhibitionDetailPage.tsx`
- Create: `src/features/exhibitions/pages/ExhibitionDetailPage.test.tsx`
- Create: `src/features/exhibitions/pages/EditExhibitionPage.tsx`
- Create: `src/features/exhibitions/pages/AddExhibitionPage.test.tsx`
- Modify: `src/features/exhibitions/pages/AddExhibitionPage.tsx`
- Modify: `src/features/exhibitions/pages/ExhibitionListPage.tsx`
- Modify: `src/app/routes.tsx`

**Interfaces:**

- Routes: `/exhibitions`, `/exhibitions/new`, `/exhibitions/:id`, `/exhibitions/:id/edit`
- Create button label: `确认保存`
- Archive filters: `未归档 | 已归档 | 全部`
- Lifecycle controls: `标记为已取消 | 恢复为进行中`
- Optimistic conflict message: `这条记录已被更新，请重新载入后再试。`

- [ ] **Step 1: Write the form and confirmation-button tests first**

Require all three date modes, validation messages, source URL validation, a default `Asia/Shanghai` time zone from settings, and one call despite fast double click:

```tsx
await user.dblClick(screen.getByRole("button", { name: "确认保存" }));
expect(createConfirmedExhibition).toHaveBeenCalledTimes(1);
expect(createConfirmedExhibition).toHaveBeenCalledWith(
  expect.objectContaining({
    provenance: { kind: "manual" },
    sourceImageDraftIds: [],
  }),
);
```

Editing fields before clicking must produce zero backend writes.

```powershell
pnpm test:run src/features/exhibitions/components/ExhibitionFieldsForm.test.tsx src/features/exhibitions/pages/AddExhibitionPage.test.tsx
```

Expected: fail because the form and manual confirmation flow do not exist.

- [ ] **Step 2: Implement manual create and reusable fields**

Use React Hook Form with `zodResolver`. Disable `确认保存` while invalid or saving. On a command failure, retain all user-entered values. Success navigates to the created detail page.

- [ ] **Step 3: Write list and detail action tests**

Test search, empty state, pagination, archive filter, visible `[已取消]` text, explicit archive/cancel confirmations, revision conflict, and delete confirmation. A cleanup warning after database deletion is shown as a warning, not a failed delete.

- [ ] **Step 4: Implement list/detail/edit actions**

Render derived status as text. Archive and cancellation must remain separate controls and can coexist. Edit sends the revision loaded with the record. Do not implement automatic merging after a conflict.

- [ ] **Step 5: Verify user flows and commit**

```powershell
pnpm test:run src/features/exhibitions
pnpm typecheck
pnpm build
git add src/features/exhibitions src/app/routes.tsx
git diff --cached --check
git commit -m "feat: add local Exhibition management interface"
```

### Task 4: Display Inclusive Exhibition Ranges in FullCalendar 7

**Files:**

- Create: `src/features/calendar/calendarAdapter.ts`
- Create: `src/features/calendar/calendarAdapter.test.ts`
- Create: `src/features/calendar/components/CalendarEventContent.tsx`
- Create: `src/features/calendar/components/UndatedExhibitions.tsx`
- Create: `src/features/calendar/components/UndatedExhibitions.test.tsx`
- Create: `src/features/calendar/pages/CalendarPage.test.tsx`
- Modify: `src/features/calendar/pages/CalendarPage.tsx`
- Modify: `package.json`
- Modify: `pnpm-lock.yaml`

**Interfaces:**

```ts
export type CalendarRangeQuery = {
  startDate: string;
  endDateExclusive: string;
  includeArchived: boolean;
};

export function exhibitionToCalendarEvent(exhibition: ExhibitionSummary): EventInput | null;
```

- [ ] **Step 1: Install the aligned v7 packages and write failing adapter tests**

```powershell
pnpm add @fullcalendar/core@7.0.2 @fullcalendar/react@7.0.2
```

Use v7 subpath plugins; do not install the v6-only standalone daygrid package. Test:

```ts
expect(exhibitionToCalendarEvent(range)).toMatchObject({
  id: range.id,
  start: "2026-07-30",
  end: "2026-08-03",
  allDay: true,
});
expect(exhibitionToCalendarEvent(undated)).toBeNull();
```

The range above has inclusive database end `2026-08-02`.

```powershell
pnpm test:run src/features/calendar/calendarAdapter.test.ts
```

Expected: fail because the FullCalendar adapter is not implemented.

- [ ] **Step 2: Implement the adapter and accessible cancelled rendering**

Import:

```tsx
import FullCalendar from "@fullcalendar/react";
import dayGridPlugin from "@fullcalendar/react/daygrid";
import zhCnLocale from "@fullcalendar/core/locales/zh-cn";
import "@fullcalendar/react/skeleton.css";
```

Cancelled entries include `[已取消]` in the title and a visible `已取消` badge in `eventContent`; color alone is insufficient. Archived entries are excluded by the default command query.

- [ ] **Step 3: Write and implement visible-range request ordering**

`datesSet` must request its exact start-inclusive/end-exclusive dates. Give each request a monotonically increasing sequence number; only the newest response may replace events. Test a slow January response arriving after a fast February response.

- [ ] **Step 4: Add undated records and detail navigation**

The `日期待补充` section calls `listExhibitions` with `dateKind: "unknown"` and `archiveFilter: "unarchived"`. Event click and undated item click navigate to `/exhibitions/:id`. Multiple exhibitions on the same dates remain separate event IDs.

- [ ] **Step 5: Verify and commit**

```powershell
pnpm test:run src/features/calendar
pnpm typecheck
pnpm build
git add src/features/calendar package.json pnpm-lock.yaml
git diff --cached --check
git commit -m "feat: display Exhibition ranges in FullCalendar"
```

### Task 5: Prove the Offline Exhibition Persistence Increment

**Files:**

- Create: `e2e/exhibition-shell.spec.ts`
- Modify: `e2e/support/mockTauri.ts`
- Modify: `docs/superpowers/plans/2026-07-31-exhibition-note-core-mvp-index.md`

**Interfaces:**

- Browser E2E mock: deterministic in-memory command adapter for visible UI behavior only.
- Native acceptance: the actual Tauri/Rust/SQLite app and its generated app-local-data directory.

- [ ] **Step 1: Add the browser journey test**

The mock must implement only the named Exhibition commands and optimistic revision behavior. Test manual create, immediate list appearance, calendar appearance, edit, cancel text, archive removal, and unarchive restoration. Clearly label this as UI integration, not persistence proof.

```powershell
pnpm test:e2e --grep "manual Exhibition journey"
```

- [ ] **Step 2: Run the native persistence acceptance**

In `pnpm tauri dev`, create these records:

```text
one unknown-date exhibition
one single-day exhibition
one multi-day cross-month exhibition
one cross-year exhibition
two simultaneous exhibitions
one cancelled exhibition
one archived exhibition
```

Close the app completely, restart it, and verify all records, statuses, revisions, and calendar ranges. Change Windows system time zone away from `Asia/Shanghai` and confirm a record with `Asia/Shanghai` still derives the correct date phase.

- [ ] **Step 3: Run the full gate and commit the acceptance additions**

```powershell
pnpm test:e2e
pnpm verify
pnpm tauri build --debug
git diff --check
git status --short
```

Mark plan 03 complete in the index only after the native restart check succeeds.

```powershell
git add e2e/exhibition-shell.spec.ts e2e/support/mockTauri.ts docs/superpowers/plans/2026-07-31-exhibition-note-core-mvp-index.md
git diff --cached --check
git commit -m "test: verify offline Exhibition management flow"
```

## Plan Acceptance Criteria

- [ ] Manual creation writes only after an explicit `确认保存` click and Rust revalidation.
- [ ] List, search, detail, edit, revision conflicts, cancellation, archive/unarchive, and delete behave as specified.
- [ ] Unknown, single-day, multi-day, simultaneous, cross-month, and cross-year exhibitions render correctly.
- [ ] FullCalendar gets a next-day exclusive end while SQLite retains the inclusive end.
- [ ] Cancelled entries have text as well as visual styling; archived entries are hidden by default.
- [ ] Derived phases use each record's IANA time zone and remain correct when Windows uses another zone.
- [ ] Closing and reopening the real Tauri app preserves all records.
- [ ] No VisitPlan, actual visit time, `.ics`, Outlook, DeepSeek request, or OCR implementation exists yet.
