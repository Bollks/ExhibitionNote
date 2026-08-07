# ExhibitionNote Core MVP Implementation Plan Index

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** 按已确认设计规格交付一个仅供个人使用、数据完全保存在 Windows 本机的 ExhibitionNote 核心 MVP，并把 OCR 作为只有通过质量门槛才进入发布包的条件能力。

**Architecture:** React 前端只负责交互、候选数据与展示；Tauri Rust 后端负责可信校验、SQLite、文件耐久性、DeepSeek 网络请求、备份恢复和数据交换。正式数据由当前 active generation 中的 SQLite 与其引用的不可变附件共同组成，所有模型或 OCR 结果都必须经过用户确认才可进入正式数据集。

**Tech Stack:** Tauri 2、Rust stable MSVC、React 19、TypeScript 7、Vite 8、Tailwind CSS 4、FullCalendar 7、Zod 4、SQLite/rusqlite、Vitest、Playwright（快速 renderer-only）与 WebdriverIO/Tauri official driver（真实 Windows WebView2）、DeepSeek Chat Completions API；条件 OCR 使用 PaddleOCR.js 与 PP-OCRv6 small。

## Global Constraints

- 设计规格是唯一产品依据：[2026-07-31-exhibition-note-core-mvp-design.md](../specs/2026-07-31-exhibition-note-core-mvp-design.md)。实施发现冲突时先修订规格并重新确认，不凭实现便利静默改变需求。
- 核心 MVP 不创建 `VisitPlan`，不生成 `.ics`，不接入 Microsoft Graph，也不把“实际参观日期”写入 Exhibition。
- SQLite 随应用内置并位于 Tauri 应用数据目录；用户无需安装 SQLite、Access 或其他数据库软件。Access 不作为运行时依赖。
- DeepSeek 使用联网 API；不安装本地 LLM。API Key 只进入 Windows 凭据管理器，绝不进入 SQLite、日志、备份、导出或前端响应。
- DeepSeek 与 OCR 只能生成内存候选。只有用户在复核页点击一次“确认保存”，Rust 再次校验成功后，才允许创建 Exhibition 或正式附件。
- 所有 Tauri request/response DTO 使用 camelCase JSON；Rust 内部字段使用 snake_case 并通过 `serde(rename_all = "camelCase")` 映射。active marker、restore journal、artifact manifest、JSON export 和 session inventory 是磁盘格式，固定使用 strict snake_case 与 golden fixture，不能套用 DTO 规则。
- 所有日期在业务边界使用实际存在的 `YYYY-MM-DD` 公历纯日期；SQLite 保存包含式结束日，FullCalendar 接收次日排他结束边界。
- 所有 ID 使用应用生成的 UUID 字符串；所有审计时刻使用 UTC Unix 毫秒；每条 Exhibition 保存自己的 IANA 时区。
- Rust 是最终业务校验权威。前端 Zod 用于即时反馈，但任何 Tauri command 都必须能安全拒绝绕过前端的非法输入。
- 不记录用户原文、OCR 文本、模型正文、图片、Authorization 或 API Key。日志只允许白名单元数据和随机关联 UUID。
- 不执行递归或批量删除。清理只能先解析并验证一个明确文件路径，再逐个删除；无法满足时停止并交由用户手动处理。
- 不上传 GitHub，除非用户另行明确要求。每个任务只创建本地小提交。
- 初始 Schema 建立后，到第 6 份计划完成可恢复备份前，冻结数据库 Schema；若尚无真实用户数据，必要修正应修改 `0001_initial.sql`，不得提前创建无备份迁移。
- OCR 源码可以存在，但基础构建必须从 Vite emitted module graph 与安装资源清单中排除 PaddleOCR、模型、WASM、OpenCV 与 Worker。只有质量门槛全部通过才生成 OCR 发布构建。
- 正式产品身份固定为 `ExhibitionNote` / `app.exhibitionnote.desktop`，Windows 发布目标固定为 `x86_64-pc-windows-msvc`；测试/基准使用不同 identifier 和数据根。

---

## 1. Execution Order

```text
01 Foundation and application shell
  -> 02 Durable local data core
       -> 03 Exhibition management and calendar
            -> 04 DeepSeek extraction and confirmation
            -> 05 Conditional local OCR (optional release capability)
       -> 06 Backup, migration safety, and restore
            -> 07 Import/export, packaging, and release acceptance
```

第 4 份计划依赖第 3 份计划的正式创建事务。第 5 份计划依赖第 4 份计划的候选/确认流程，以及第 2、3 份计划的附件表与创建事务。第 6 份计划建立后，才允许新增第二条及后续数据库迁移。第 7 份计划的任何导入写入必须先成功调用第 6 份计划的 `pre_import` 备份。

- [x] [01 — Foundation and Application Shell](2026-07-31-exhibition-note-01-foundation-shell.md)
- [x] [02 — Durable Local Data Core](2026-07-31-exhibition-note-02-local-data-core.md)
- [x] [03 — Exhibition Management and Calendar](2026-07-31-exhibition-note-03-exhibition-calendar.md)
- [x] [04 — DeepSeek Extraction and Confirmation](2026-07-31-exhibition-note-04-deepseek-confirmation.md)
- [x] [05 — Conditional Local OCR](2026-07-31-exhibition-note-05-conditional-ocr.md)（门槛结论：暂不随基础版发布）
- [x] [06 — Backup and Restore](2026-07-31-exhibition-note-06-backup-restore.md)
- [x] [07 — Import, Export, Packaging, and Release](2026-07-31-exhibition-note-07-transfer-release.md)（自动验收完成，安装体验待集中人工核验）

每份计划完成时软件都必须保持可启动、可测试。OCR 门槛失败是第 5 份计划的有效结果：此时基础构建继续进入第 6、7 份计划，图片入口和 OCR 资源保持关闭。

## 2. Locked Dependency Versions

实施开始时使用下列精确版本生成 lockfile；除修复已证实的兼容性或安全问题外，不在同一任务中顺手升级：

| 领域 | 固定版本 |
|---|---|
| Node.js | 当前本机 `22.14.0`；满足 Vite 8 的 `>=22.12` 分支 |
| pnpm | `11.9.0` |
| Tauri CLI / JS API | `2.11.4` / `2.11.1` |
| Rust `tauri` / `tauri-build` | `2.11.5` / `2.6.3` |
| React / React DOM | `19.2.8` |
| TypeScript / Vite / React plugin | `7.0.2` / `8.2.0` / `6.0.5` |
| Tailwind / Vite plugin | `4.3.3` / `4.3.3` |
| React Router | `7.18.2`，使用 `HashRouter`，避免 Tauri 自定义协议刷新路径问题 |
| FullCalendar React | `7.0.2`，从 `@fullcalendar/react/daygrid` 使用月视图 |
| Temporal polyfill | `temporal-polyfill@1.0.2` |
| Zod | `4.4.3` |
| React Hook Form / resolvers | `7.83.0` / `5.5.7` |
| Vitest / jsdom | `4.1.10` / `30.0.1` |
| Testing Library React / user-event / jest-dom | `16.3.2` / `14.6.1` / `7.0.0` |
| Playwright | `1.62.1` |
| WebdriverIO / Tauri service / tauri-driver | WDIO packages `9.27.1` / `@wdio/tauri-service@1.2.0` / `tauri-driver 2.0.6`（EdgeDriver 动态匹配 Evergreen WebView2） |
| rusqlite / tokio-rusqlite | `0.40.1` / `0.7.0` |
| serde / serde_json / thiserror | `1.0.229` / `1.0.151` / `2.0.19` |
| reqwest / tokio | `0.13.4` / `1.53.1` |
| futures-util | `0.3.31` |
| uuid / chrono / chrono-tz / url | `1.24.0` / `0.4.45` / `0.10.4` / `2.5.8` |
| sha2 / hex / zip / csv | `0.11.0` / `0.4.3` / `8.6.0` / `1.4.0` |
| windows / zeroize / image | `0.62.2` / `1.9.0` / `0.25.10` |
| webp / Tauri dialog plugin | `0.3.1` / `2.7.2` |
| PaddleOCR.js / OpenCV.js / ONNX Runtime Web | `@paddleocr/paddleocr-js@0.4.2` / `@techstark/opencv-js@4.12.0-release.1` / `onnxruntime-web@1.24.3`，仅 OCR 构建可达 |

`pnpm-lock.yaml` 与 `Cargo.lock` 都必须提交。OCR 模型与复制出的 ORT WASM/MJS 使用独立 SHA-256 清单；OpenCV 与 module Worker 由精确包版本、pnpm integrity 和 OCR 构建清单共同审计，不能依赖浮动传递版本。

## 3. Target Project Structure

```text
ExhibitionNote/
├─ contracts/fixtures/
├─ docs/
│  ├─ superpowers/specs/
│  ├─ superpowers/plans/
│  ├─ quality/
│  └─ testing/
├─ benchmarks/ocr/
├─ e2e/
├─ scripts/
├─ src/
│  ├─ app/
│  │  ├─ App.tsx
│  │  ├─ routes.tsx
│  │  └─ AppShell.tsx
│  ├─ config/
│  ├─ features/
│  │  ├─ exhibitions/
│  │  │  ├─ add/
│  │  │  ├─ api/
│  │  │  ├─ components/
│  │  │  ├─ model/
│  │  │  └─ pages/
│  │  ├─ calendar/
│  │  ├─ extraction/
│  │  ├─ settings/
│  │  ├─ backup/
│  │  ├─ transfer/
│  │  └─ ocr/
│  ├─ generated/
│  ├─ shared/
│  │  ├─ contracts/
│  │  ├─ lib/
│  │  └─ ui/
│  ├─ test/
│  ├─ main.tsx
│  └─ styles.css
├─ src-tauri/
│  ├─ capabilities/default.json
│  ├─ migrations/0001_initial.sql
│  ├─ src/
│  │  ├─ commands/
│  │  ├─ db/
│  │  ├─ domain/
│  │  ├─ generation/
│  │  ├─ security/
│  │  ├─ services/
│  │  ├─ app_paths.rs
│  │  ├─ durable_fs.rs
│  │  ├─ error.rs
│  │  ├─ lib.rs
│  │  ├─ main.rs
│  │  ├─ state.rs
│  │  └─ write_gate.rs
│  ├─ tests/
│  ├─ build.rs
│  ├─ Cargo.toml
│  ├─ Cargo.lock
│  └─ tauri.conf.json
├─ index.html
├─ package.json
├─ pnpm-lock.yaml
├─ tsconfig.json
├─ tsconfig.node.json
└─ vite.config.ts
```

Feature 目录可以依赖 `shared`，不能反向让 `shared` 依赖具体 feature。前端不得直接操作文件系统或数据库。`commands` 只做 DTO 解码、身份/参数检查和服务调用；SQL 留在 `db`，业务规则留在 `domain`/`services`。

## 4. Locked Cross-Layer Contracts

### Command errors

所有 Tauri 错误统一为：

```ts
export type CommandError = {
  code: string;
  message: string;
  retryable: boolean;
  requestId: string;
  fieldErrors?: Record<string, string>;
};
```

`message` 只能是适合用户查看且不包含外部响应正文的白名单文本。前端 `invokeCommand` 对成功 DTO 和错误 DTO 都执行 Zod 校验；无法识别的错误统一变成 `unexpected_command_error`。

### Date and status semantics

```ts
export type DateKind = "unknown" | "single_day" | "range";
export type LifecycleStatus = "active" | "cancelled";
export type DerivedStatus = "date_unknown" | "upcoming" | "ongoing" | "ended";
```

`DerivedStatus` 永不持久化。计算时把当前 UTC 时刻转换到该记录的 IANA 时区，再用当地日期比较。归档由 `archivedAtMs !== null` 表示，与 `lifecycleStatus` 正交。

### Persistence ownership

```text
active-generation.json
  -> store/generations/<uuid>/
       |- exhibition-note.sqlite3
       `- attachments/<attachment-uuid>.webp
```

应用只打开 marker 指向的一代。任何恢复都先完整构造并验证新代，再原子替换小 marker；不得原地覆盖当前数据库或附件。

所有正式写操作先从唯一 `DataWriteGate` 取得不可伪造的 `DataWritePermit`。迁移、导入和恢复在同一 permit 下完成“重新验证 → 安全备份 → 提交”，备份服务不得重入取得写锁。

### Release variants

```text
base build: VITE_OCR_ENABLED=false + Cargo default features
OCR build:  VITE_OCR_ENABLED=true  + Cargo feature `ocr` + passing gate report
```

OCR 开关是构建时决定，不是运行时下载或切换。正式发布只能选择已有门槛报告对应的构建变体。

## 5. Definition of Done for Every Plan

- 每个任务遵循红—绿—整理：先运行目标测试并确认因缺失行为而失败，再写最小实现，再运行目标测试和受影响的完整测试集。
- TypeScript 代码通过 `pnpm typecheck`、`pnpm lint`、`pnpm test --run`；Rust 代码通过 `cargo fmt --check`、`cargo clippy --all-targets --all-features -- -D warnings`、`cargo test`。
- 任何失败测试都必须先查清原因；不得为了“变绿”删除测试、放宽规格或隐藏错误。
- 每个任务结束前检查 `git diff --check` 和 `git status --short`，只提交该任务列出的文件，不混入用户已有改动。
- 每份计划最后执行一次从用户视角的可见验收，并更新本索引对应复选框；自动化通过不能替代计划中明确列出的 Windows 人工验收。
- 不宣称完成，直到执行计划的验证命令在当前工作区获得新的通过结果。

## 6. Current Machine Prerequisite Result

已确认本机存在 Node.js、pnpm、Git 和 WebView2；当前没有 Rust、MSVC C++ Build Tools 与 Windows SDK。第 1 份计划会先安装并验证这些 Tauri Windows 前置条件。计划编写阶段不安装任何系统组件。

参考的当前官方资料：

- [Tauri Windows prerequisites](https://v2.tauri.app/start/prerequisites/)
- [Tauri capabilities](https://v2.tauri.app/security/capabilities/)
- [Tailwind CSS with Vite](https://tailwindcss.com/docs/installation/using-vite)
- [FullCalendar React integration](https://fullcalendar.io/docs/react)
- [FullCalendar exclusive end semantics](https://fullcalendar.io/docs/event-parsing)
- [DeepSeek Chat Completions](https://api-docs.deepseek.com/api/create-chat-completion/)
- [PaddleOCR.js SDK](https://github.com/PaddlePaddle/PaddleOCR/blob/main/paddleocr-js/packages/core/README.md)
- [ONNX Runtime Web environment flags](https://onnxruntime.ai/docs/tutorials/web/env-flags-and-session-options.html)
- [Tauri WebDriver testing](https://v2.tauri.app/develop/tests/webdriver/)
- [Microsoft WebView2 WebDriver](https://learn.microsoft.com/en-us/microsoft-edge/webview2/how-to/webdriver)
- [SQLite VACUUM](https://www.sqlite.org/lang_vacuum.html)
