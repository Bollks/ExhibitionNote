# ExhibitionNote Foundation and Application Shell Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** 在当前只有设计文档的仓库中建立可重复构建、可测试、单实例运行的 Tauri 2 + React Windows 应用骨架。

**Architecture:** Vite 构建 React 单页界面，Tauri 暴露最小的类型化 IPC 边界。公共错误契约由 TypeScript Zod 与 Rust serde 共同验证；主窗口使用 HashRouter，第二次启动只聚焦已有窗口。

**Tech Stack:** Rust 1.97.1 stable MSVC、Tauri 2.11、Node 22.14、pnpm 11.9、React 19.2、TypeScript 7、Vite 8.2、Tailwind 4.3、Vitest 4.1、Testing Library、Playwright 1.62。

## Global Constraints

- 本计划只建立骨架、测试边界与主导航，不实现 SQLite、展览、DeepSeek、OCR、备份或导入导出。
- 安装 Visual Studio Build Tools 与 Rust 是系统级变化；执行到 Task 1 前先向用户说明将安装的组件，随后使用官方 Windows/Tauri 前置条件。
- 使用 `pnpm-lock.yaml` 与 `Cargo.lock`，不生成 npm/yarn lockfile。
- Tauri 前端 CSP 不允许直接连接 DeepSeek；未来联网请求只从 Rust 发出。
- capability 从 `core:default` 起步，后续权限必须由具体计划显式增加。
- 本计划不上传 GitHub，只创建本地提交。

---

### Task 1: Install the Windows Toolchain and Boot a Tested Tauri Shell

**Files:**

- Create: `.editorconfig`
- Create: `.gitignore`
- Create: `.prettierignore`
- Create: `.nvmrc`
- Create: `rust-toolchain.toml`
- Create: `package.json`
- Create: `pnpm-lock.yaml`
- Create: `index.html`
- Create: `tsconfig.json`
- Create: `tsconfig.app.json`
- Create: `tsconfig.node.json`
- Create: `eslint.config.mjs`
- Create: `vite.config.ts`
- Create: `src/main.tsx`
- Create: `src/app/App.tsx`
- Create: `src/app/App.test.tsx`
- Create: `src/styles.css`
- Create: `src/vite-env.d.ts`
- Create: `src/test/setup.ts`
- Create: `src-tauri/Cargo.toml`
- Create: `src-tauri/Cargo.lock`
- Create: `src-tauri/build.rs`
- Create: `src-tauri/tauri.conf.json`
- Create: `src-tauri/capabilities/default.json`
- Create: `src-tauri/src/main.rs`
- Create: `src-tauri/src/lib.rs`
- Create: `assets/app-icon.svg`
- Create: `src-tauri/icons/32x32.png`
- Create: `src-tauri/icons/64x64.png`
- Create: `src-tauri/icons/128x128.png`
- Create: `src-tauri/icons/128x128@2x.png`
- Create: `src-tauri/icons/icon.png`
- Create: `src-tauri/icons/icon.icns`
- Create: `src-tauri/icons/icon.ico`
- Create: `src-tauri/icons/Square30x30Logo.png`
- Create: `src-tauri/icons/Square44x44Logo.png`
- Create: `src-tauri/icons/Square71x71Logo.png`
- Create: `src-tauri/icons/Square89x89Logo.png`
- Create: `src-tauri/icons/Square107x107Logo.png`
- Create: `src-tauri/icons/Square142x142Logo.png`
- Create: `src-tauri/icons/Square150x150Logo.png`
- Create: `src-tauri/icons/Square284x284Logo.png`
- Create: `src-tauri/icons/Square310x310Logo.png`
- Create: `src-tauri/icons/StoreLogo.png`

**Interfaces:**

- Bundle identifier: `app.exhibitionnote.desktop`
- Product name: `ExhibitionNote`
- Main window label/title: `main` / `展览笔记`
- Development URL: `http://localhost:1420`
- Rust entry point: `exhibition_note_lib::run()`
- Initial visible contract: heading `ExhibitionNote` and text `本地展览管理`

- [ ] **Step 1: Record the expected prerequisite failure, then install the missing toolchain**

Run the probes first. `rustc`, `cargo`, and MSVC discovery must currently fail; preserve the command output in the task notes rather than creating a repository artifact.

```powershell
rustc --version
cargo --version
& "${env:ProgramFiles(x86)}\Microsoft Visual Studio\Installer\vswhere.exe" -latest -products * -requires Microsoft.VisualStudio.Component.VC.Tools.x86.x64
```

Install the required components and pin Rust:

```powershell
winget install --exact --id Microsoft.VisualStudio.2022.BuildTools --override "--wait --passive --add Microsoft.VisualStudio.Workload.VCTools --includeRecommended"
winget install --exact --id Rustlang.Rustup
rustup toolchain install 1.97.1-x86_64-pc-windows-msvc --profile minimal --component rustfmt --component clippy
rustup default 1.97.1-x86_64-pc-windows-msvc
```

Restart the terminal environment, then require all probes to pass:

```powershell
rustc -Vv
cargo --version
cargo fmt --version
cargo clippy --version
```

- [ ] **Step 2: Pin the runtimes and install exact JavaScript dependencies**

Write `rust-toolchain.toml` exactly as:

```toml
[toolchain]
channel = "1.97.1"
components = ["rustfmt", "clippy"]
targets = ["x86_64-pc-windows-msvc"]
profile = "minimal"
```

Set `.nvmrc` to `22.14.0`, create the package manifest with `packageManager: "pnpm@11.9.0"`, then install:

```powershell
pnpm add @tauri-apps/api@2.11.1 react@19.2.8 react-dom@19.2.8 react-router@7.18.2 zod@4.4.3
pnpm add -D @tauri-apps/cli@2.11.4 @vitejs/plugin-react@6.0.5 vite@8.2.0 typescript@7.0.2 tailwindcss@4.3.3 @tailwindcss/vite@4.3.3 vitest@4.1.10 jsdom@30.0.1 @testing-library/react@16.3.2 @testing-library/user-event@14.6.1 @testing-library/jest-dom@7.0.0 @types/react@19.2.18 @types/react-dom@19.2.4 @types/node@22.20.1 eslint@10.8.0 typescript-eslint@8.65.0 eslint-plugin-react-hooks@7.1.1 eslint-plugin-react-refresh@0.5.3 prettier@3.9.6
```

The scripts in `package.json` must be:

```json
{
  "scripts": {
    "dev": "vite --port 1420",
    "build": "tsc -b && vite build",
    "tauri": "tauri",
    "typecheck": "tsc -b --pretty false",
    "lint": "eslint . --max-warnings 0",
    "format:check": "prettier --check .",
    "test": "vitest",
    "test:run": "vitest run"
  }
}
```

- [ ] **Step 3: Write the failing React smoke test**

Create `src/app/App.test.tsx` before `App.tsx`:

```tsx
import { render, screen } from "@testing-library/react";
import { describe, expect, it } from "vitest";
import { App } from "./App";

describe("App", () => {
  it("shows the local exhibition shell", () => {
    render(<App />);
    expect(screen.getByRole("heading", { name: "ExhibitionNote" })).toBeVisible();
    expect(screen.getByText("本地展览管理")).toBeVisible();
  });
});
```

Run and confirm failure because `App` or the test environment is not yet implemented:

```powershell
pnpm test:run src/app/App.test.tsx
```

- [ ] **Step 4: Implement the minimal shell and Tauri host**

Configure Vitest in `vite.config.ts` with `environment: "jsdom"` and `setupFiles: ["./src/test/setup.ts"]`. The setup file imports `@testing-library/jest-dom/vitest`, so both runtime matchers and TypeScript matcher augmentation are active for the first test. Create an ESLint 10 flat config in `eslint.config.mjs` using `typescript-eslint`, `eslint-plugin-react-hooks`, and `eslint-plugin-react-refresh`, and ignore only generated `dist/` and `src-tauri/target/`. `.prettierignore` excludes `dist/`, `src-tauri/target/`, generated icons, vendored OCR binaries, the ignored OCR corpus, and `docs/superpowers/`; it does not exclude application source or tests. Configure Tailwind through `@tailwindcss/vite` and put this in `src/styles.css`:

```css
@import "tailwindcss";

:root {
  font-family: "Segoe UI", "Microsoft YaHei UI", sans-serif;
  color: #1f2937;
  background: #f7f5f2;
}
```

Implement the minimum React view:

```tsx
export function App() {
  return (
    <main className="min-h-screen p-8">
      <h1 className="text-2xl font-semibold">ExhibitionNote</h1>
      <p className="mt-2 text-sm text-slate-600">本地展览管理</p>
    </main>
  );
}
```

Configure `src-tauri/tauri.conf.json` with `beforeDevCommand: "pnpm dev"`, `beforeBuildCommand: "pnpm build"`, `frontendDist: "../dist"`, the locked identifier, one `main` window, and CSP `default-src 'self'; img-src 'self' asset: blob: data:; style-src 'self' 'unsafe-inline'; connect-src 'self' ipc: http://ipc.localhost`.

Use only `core:default` in `src-tauri/capabilities/default.json`. Create the square transparent source at `assets/app-icon.svg`, run `pnpm tauri icon assets/app-icon.svg`, and configure the five desktop icon paths listed in this task under `bundle.icon`. Keep any additional CLI-generated platform icons as generated artifacts; do not remove unrelated files.

- [ ] **Step 5: Run the green checks and build the debug application**

```powershell
pnpm test:run src/app/App.test.tsx
pnpm typecheck
pnpm build
cargo check --manifest-path src-tauri/Cargo.toml
pnpm tauri build --debug
```

Expected: the test passes, Vite emits `dist`, Cargo checks successfully, and Tauri produces a debug Windows bundle.

- [ ] **Step 6: Commit the scaffold**

```powershell
git add .editorconfig .gitignore .prettierignore .nvmrc rust-toolchain.toml package.json pnpm-lock.yaml index.html tsconfig.json tsconfig.app.json tsconfig.node.json eslint.config.mjs vite.config.ts assets/app-icon.svg src src-tauri
git diff --cached --check
git commit -m "chore: scaffold Tauri React desktop application"
```

### Task 2: Establish Shared Error Contracts and Validated IPC

**Files:**

- Create: `contracts/fixtures/command-error.json`
- Create: `src/shared/contracts/command.ts`
- Create: `src/shared/contracts/command.test.ts`
- Create: `src/shared/lib/invoke.ts`
- Create: `src/shared/lib/invoke.test.ts`
- Create: `src/shared/contracts/app.ts`
- Create: `src/features/settings/api/appInfo.ts`
- Create: `src/test/tauri.ts`
- Create: `src-tauri/src/error.rs`
- Create: `src-tauri/src/commands/mod.rs`
- Create: `src-tauri/src/commands/app.rs`
- Create: `src-tauri/tests/command_contract.rs`
- Modify: `vite.config.ts`
- Modify: `src-tauri/src/lib.rs`

**Interfaces:**

```ts
export type CommandError = {
  code: string;
  message: string;
  retryable: boolean;
  requestId: string;
  fieldErrors?: Record<string, string>;
};

export function invokeCommand<T>(
  command: string,
  args: Record<string, unknown> | undefined,
  output: z.ZodType<T>,
): Promise<T>;

export type AppInfo = { appVersion: string; platform: "windows" };
```

```rust
pub struct CommandErrorDto {
    pub code: String,
    pub message: String,
    pub retryable: bool,
    pub request_id: Uuid,
    pub field_errors: Option<BTreeMap<String, String>>,
}

#[tauri::command]
pub fn get_app_info(app: tauri::AppHandle) -> Result<AppInfoDto, CommandErrorDto>;
```

- [ ] **Step 1: Add a shared fixture and make both contract tests fail**

Use this exact fixture:

```json
{
  "code": "validation_failed",
  "message": "请检查输入内容。",
  "retryable": false,
  "requestId": "018f89f0-8904-7cc5-b824-2f540120f25f",
  "fieldErrors": { "name": "名称不能为空。" }
}
```

The TypeScript test must require a strict Zod parse. The Rust test must serialize `CommandErrorDto` and compare it to the same parsed JSON value.

```powershell
pnpm test:run src/shared/contracts/command.test.ts
cargo test --manifest-path src-tauri/Cargo.toml --test command_contract
```

Expected: both fail because the contracts do not exist.

- [ ] **Step 2: Implement the mirrored error contract**

The Zod object uses `.strict()`, `requestId` must be UUID, and `fieldErrors` values must be non-empty. Rust uses `#[serde(rename_all = "camelCase")]`. Error construction must select messages from a local whitelist; never serialize arbitrary debug strings.

```rust
impl CommandErrorDto {
    pub fn validation(field_errors: BTreeMap<String, String>) -> Self {
        Self {
            code: "validation_failed".into(),
            message: "请检查输入内容。".into(),
            retryable: false,
            request_id: Uuid::now_v7(),
            field_errors: Some(field_errors),
        }
    }
}
```

- [ ] **Step 3: Write failing IPC wrapper cases**

Test all three paths with a mocked `@tauri-apps/api/core`:

```ts
it.each([
  ["malformed success", { appVersion: 1, platform: "windows" }],
  ["unknown failure", new Error("secret internal detail")],
])("normalizes %s", async (_name, result) => {
  invokeMock.mockImplementationOnce(() =>
    result instanceof Error ? Promise.reject(result) : Promise.resolve(result),
  );
  await expect(getAppInfo()).rejects.toMatchObject({
    code: "unexpected_command_error",
    retryable: false,
  });
});
```

Run and confirm failure:

```powershell
pnpm test:run src/shared/lib/invoke.test.ts
```

- [ ] **Step 4: Implement validated IPC and the health command**

`invokeCommand` must parse successful output with the supplied schema, parse structured rejections with `commandErrorSchema`, and map anything else to a locally created `unexpected_command_error` without copying the thrown message. Register `get_app_info` and return Cargo package version plus literal `windows`.

- [ ] **Step 5: Verify and commit**

```powershell
pnpm test:run src/shared/contracts/command.test.ts src/shared/lib/invoke.test.ts
cargo test --manifest-path src-tauri/Cargo.toml --test command_contract
cargo test --manifest-path src-tauri/Cargo.toml commands::app
pnpm typecheck
git add contracts src/shared src/features/settings/api src/test src-tauri/src/error.rs src-tauri/src/commands src-tauri/src/lib.rs vite.config.ts
git diff --cached --check
git commit -m "test: establish validated application command boundary"
```

### Task 3: Build the Accessible Chinese Navigation Shell

**Files:**

- Create: `src/app/AppShell.tsx`
- Create: `src/app/AppShell.test.tsx`
- Create: `src/app/routes.tsx`
- Create: `src/shared/ui/FeaturePendingPanel.tsx`
- Create: `src/shared/ui/StartupError.tsx`
- Create: `src/features/calendar/pages/CalendarPage.tsx`
- Create: `src/features/exhibitions/pages/ExhibitionListPage.tsx`
- Create: `src/features/exhibitions/pages/AddExhibitionPage.tsx`
- Create: `src/features/settings/pages/SettingsPage.tsx`
- Modify: `src/app/App.tsx`
- Modify: `src/styles.css`

**Interfaces:**

- Hash routes: `/calendar`, `/exhibitions`, `/exhibitions/new`, `/settings`
- Primary navigation labels: `日历`, `展览列表`, `添加展览`, `设置`
- Startup states: `loading | ready | error`
- `AppShell` must expose one `<main id="main-content">` and an accessible skip link.

- [ ] **Step 1: Write the navigation and startup-state tests first**

```tsx
it("offers the four primary destinations", async () => {
  renderAppAt("/calendar");
  expect(screen.getByRole("link", { name: "日历" })).toHaveAttribute("aria-current", "page");
  expect(screen.getByRole("link", { name: "展览列表" })).toBeVisible();
  expect(screen.getByRole("link", { name: "添加展览" })).toBeVisible();
  expect(screen.getByRole("link", { name: "设置" })).toBeVisible();
});
```

Add tests for keyboard navigation, an IPC loading state, and a sanitized startup error. Run:

```powershell
pnpm test:run src/app/AppShell.test.tsx
```

Expected: fail because routes and shell do not exist.

- [ ] **Step 2: Implement HashRouter and the shell**

Use `HashRouter`, `Routes`, `Route`, `NavLink`, and `Navigate`. The root route redirects to `/calendar`. Keep page components as clearly labelled pending-feature panels that say the feature is being prepared; do not simulate saved data.

```tsx
<Routes>
  <Route element={<AppShell />}>
    <Route index element={<Navigate replace to="/calendar" />} />
    <Route path="/calendar" element={<CalendarPage />} />
    <Route path="/exhibitions" element={<ExhibitionListPage />} />
    <Route path="/exhibitions/new" element={<AddExhibitionPage />} />
    <Route path="/settings" element={<SettingsPage />} />
  </Route>
</Routes>
```

Use neutral warm colors, visible focus rings, text labels in addition to icons, and responsive navigation that remains usable at 1,024×720.

- [ ] **Step 3: Run tests, inspect the rendered shell, and commit**

```powershell
pnpm test:run src/app/App.test.tsx src/app/AppShell.test.tsx
pnpm typecheck
pnpm build
pnpm tauri dev
git add src/app src/shared/ui src/features/calendar/pages src/features/exhibitions/pages src/features/settings/pages src/styles.css
git diff --cached --check
git commit -m "feat: add accessible desktop navigation shell"
```

Manual check: all four destinations can be reached with keyboard only, window resize does not obscure content, and no pending-feature panel claims that data is already stored.

### Task 4: Enforce Single Instance and Minimize the Security Surface

**Files:**

- Create: `src-tauri/src/single_instance.rs`
- Create: `src-tauri/tests/single_instance_policy.rs`
- Create: `src-tauri/src/logging.rs`
- Create: `src-tauri/tests/logging_policy.rs`
- Modify: `src-tauri/Cargo.toml`
- Modify: `src-tauri/src/lib.rs`
- Modify: `src-tauri/capabilities/default.json`
- Modify: `src-tauri/tauri.conf.json`

**Interfaces:**

```rust
pub trait MainWindowControl {
    fn unminimize(&self) -> tauri::Result<()>;
    fn show(&self) -> tauri::Result<()>;
    fn set_focus(&self) -> tauri::Result<()>;
}

pub fn restore_main_window(window: &impl MainWindowControl) -> Result<(), CommandErrorDto>;

#[derive(Clone, Copy, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum SafeOperation {
    AppStart,
    SecondInstance,
    GetAppInfo,
}

#[derive(Clone, Copy, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum SafeResultCode {
    Ok,
    InvalidRequest,
    InternalError,
}

pub struct SafeEvent {
    pub operation: SafeOperation,
    pub elapsed_ms: u64,
    pub result_code: SafeResultCode,
    pub request_id: Uuid,
}
```

- [ ] **Step 1: Write failing ordering and log-allowlist tests**

The fake window must record exactly:

```rust
assert_eq!(calls, vec!["unminimize", "show", "set_focus"]);
```

The logging test serializes every current enum variant and proves there are no fields named `text`, `content`, `image`, `authorization`, `api_key`, or `path`. A compile-fail doctest demonstrates that arbitrary strings cannot be passed as operations or result codes. Run:

```powershell
cargo test --manifest-path src-tauri/Cargo.toml --test single_instance_policy
cargo test --manifest-path src-tauri/Cargo.toml --test logging_policy
```

- [ ] **Step 2: Implement the plugin and safe metadata logger**

Add exact dependency `tauri-plugin-single-instance = "=2.4.3"`. Register it as the first plugin in the builder. On a second launch, ignore argv and current directory, obtain window `main`, then unminimize, show, and focus. Logging accepts only a `SafeEvent`; extending the logger requires adding reviewed enum variants, and content-bearing strings have no API surface.

- [ ] **Step 3: Audit permissions and CSP**

Keep only `core:default` in the capability. Confirm there is no shell, filesystem, HTTP, clipboard, dialog, or opener permission yet. Confirm `connect-src` contains only Tauri IPC origins, not wildcard or DeepSeek.

```powershell
rg -n 'all|shell|fs:|http:|clipboard|dialog|opener|deepseek|\*' src-tauri/capabilities src-tauri/tauri.conf.json
```

Review every match manually; only schema/URL syntax required by Tauri may remain.

- [ ] **Step 4: Verify two-launch behavior and commit**

```powershell
cargo test --manifest-path src-tauri/Cargo.toml --test single_instance_policy --test logging_policy
pnpm tauri build --debug
```

Launch the generated executable, minimize it, then launch the same executable again. Require one app process and the original window restored/focused.

```powershell
git add src-tauri/Cargo.toml src-tauri/Cargo.lock src-tauri/src/single_instance.rs src-tauri/src/logging.rs src-tauri/src/lib.rs src-tauri/tests src-tauri/capabilities/default.json src-tauri/tauri.conf.json
git diff --cached --check
git commit -m "feat: enforce single instance and safe diagnostics"
```

### Task 5: Add One-Command Verification and Foundation Acceptance

**Files:**

- Create: `scripts/verify.ps1`
- Create: `playwright.config.ts`
- Create: `e2e/shell.spec.ts`
- Create: `e2e/support/mockTauri.ts`
- Modify: `package.json`
- Modify: `pnpm-lock.yaml`

**Interfaces:**

- `pnpm verify`: formatting, lint, typecheck, frontend tests, web build, Rust fmt, Clippy, tests, and Cargo check.
- `pnpm test:e2e`: browser-level shell test with a mocked Tauri IPC boundary; it does not pretend to test native persistence.
- Playwright browser baseline: Chromium installed by the pinned package.

- [ ] **Step 1: Write the failing shell journey**

```ts
test("navigates through the desktop shell", async ({ page }) => {
  await page.goto("/");
  await expect(page.getByRole("heading", { name: "日历" })).toBeVisible();
  await page.getByRole("link", { name: "添加展览" }).click();
  await expect(page.getByRole("heading", { name: "添加展览" })).toBeVisible();
  await page.getByRole("link", { name: "设置" }).click();
  await expect(page.getByRole("heading", { name: "设置" })).toBeVisible();
});
```

Install browser support and run the failing test:

```powershell
pnpm add -D @playwright/test@1.62.1
pnpm exec playwright install chromium
pnpm test:e2e
```

- [ ] **Step 2: Implement deterministic web-mode IPC mocking**

`e2e/support/mockTauri.ts` exports an `installMockTauri` function that installs a narrow `window.__TAURI_INTERNALS__.invoke` mock handling only `get_app_info`; any other command throws. The spec calls `page.addInitScript(installMockTauri)` before its first navigation, so startup IPC is intercepted before the application bundle runs. Do not add production fallback data.

Create `playwright.config.ts` with these deterministic boundaries:

```ts
import { defineConfig } from "@playwright/test";

export default defineConfig({
  testDir: "./e2e",
  testMatch: ["shell.spec.ts"],
  fullyParallel: false,
  workers: 1,
  use: {
    baseURL: "http://127.0.0.1:1420",
    browserName: "chromium",
    trace: "retain-on-failure",
  },
  webServer: {
    command: "pnpm exec vite --host 127.0.0.1 --port 1420",
    url: "http://127.0.0.1:1420",
    reuseExistingServer: false,
  },
});
```

- [ ] **Step 3: Create the verification script without destructive commands**

`scripts/verify.ps1` must stop at the first failure:

```powershell
$ErrorActionPreference = "Stop"
pnpm format:check
pnpm lint
pnpm typecheck
pnpm test:run
pnpm build
cargo fmt --manifest-path src-tauri/Cargo.toml --all --check
cargo clippy --manifest-path src-tauri/Cargo.toml --all-targets --all-features -- -D warnings
cargo test --manifest-path src-tauri/Cargo.toml
cargo check --manifest-path src-tauri/Cargo.toml
```

Add these exact scripts to `package.json`:

```json
{
  "scripts": {
    "verify": "powershell -NoProfile -ExecutionPolicy Bypass -File scripts/verify.ps1",
    "test:e2e": "playwright test"
  }
}
```

- [ ] **Step 4: Run the full foundation acceptance**

```powershell
pnpm test:e2e
pnpm verify
pnpm tauri build --debug
git diff --check
git status --short
```

Expected: the shell journey and all local checks pass; the debug app starts; a second start focuses the same window; there are no database files, network calls, API keys, OCR assets, or user data in the bundle.

- [ ] **Step 5: Commit the verification harness**

```powershell
git add scripts/verify.ps1 playwright.config.ts e2e package.json pnpm-lock.yaml
git diff --cached --check
git commit -m "test: add repeatable foundation verification"
```

## Plan Acceptance Criteria

- [ ] Rust/MSVC/Windows SDK/WebView2 prerequisites are verified on this Windows machine.
- [ ] `pnpm tauri dev` opens a usable Chinese navigation shell.
- [ ] `pnpm tauri build --debug` creates a Windows debug bundle.
- [ ] A second launch focuses the existing main window instead of opening another writer process.
- [ ] Frontend IPC success and error values are Zod-validated and Rust shares the same serialized error contract.
- [ ] Default capability and CSP expose no database, file, shell, clipboard, dialog, opener, or external HTTP access.
- [ ] `pnpm verify` and `pnpm test:e2e` pass from a fresh terminal.
- [ ] No feature outside this foundation plan has been partially implemented.
