# ExhibitionNote Conditional Local OCR Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** 为截图和图片提供完全本地的 PP-OCRv6 small 识别、人工修正文稿和已确认图片持久化，同时用准确率、速度、响应性和体积门槛决定该能力是否进入正式安装包。

**Architecture:** 基础构建把 OCR runtime 别名解析到 disabled module，并由 Vite emitted module graph 与安装资源清单证明 PaddleOCR 代码和资源不可达。OCR 构建先在专用预处理 Worker 解码、校验并缩放原图，再把 transferable `ImageBitmap` 交给 PaddleOCR.js 自带 Worker；模型与 ONNX Runtime WASM 全部随包本地加载。图片先作为非正式 draft 暂存；只有用户确认创建时 Rust 才生成耐久 WebP、发布文件并在同一业务事务中写附件元数据。

**Tech Stack:** `@paddleocr/paddleocr-js@0.4.2`、PP-OCRv6 small det/rec、onnxruntime-web 1.24.3 WASM SIMD、Web Worker、Rust image 0.25.10/webp 0.3.1、SHA-256、Vitest、Windows performance benchmark。

## Global Constraints

- OCR 图片永不上传到 DeepSeek；只有用户修正后的 OCR 文本可按第 4 份计划发送。
- 运行时不得从 CDN、模型站或其他网络地址下载任何 OCR 资源。资源缺失时显示本地初始化错误并保留手动入口。
- 基础构建必须不含 PaddleOCR、模型 tar、ONNX/WASM、OpenCV.js 或 OCR Worker。OCR 是构建时变体，不是运行时下载开关。
- 输入只接受 PNG/JPEG/WebP，最多 25 MiB、最长边 12,000、解码后最多 40,000,000 像素；Rust 在持久化前重复验证。
- OCR 工作副本最长边 4,096；正式 WebP 最长边 2,560、质量 85、无 EXIF，且不可原地修改。
- 未确认图片只能在内存或 staging；取消不得留下正式附件或数据库记录。
- 任一 OCR 发布门槛失败都产生 `enabled: false` 的有效结果，随后继续交付基础 MVP。

---

### Task 1: Create a Reproducible OCR-Only Build Graph and Offline Asset Lock

**Files:**

- Create: `src/config/features.ts`
- Create: `src/features/ocr/runtime/contracts.ts`
- Create: `src/features/ocr/runtime/disabled.ts`
- Create: `src/features/ocr/runtime/real.ts`
- Create: `src/features/ocr/vendor/ocr-assets.lock.json`
- Create: `src/features/ocr/vendor/models/PP-OCRv6_small_det_onnx_infer.tar`
- Create: `src/features/ocr/vendor/models/PP-OCRv6_small_rec_onnx_infer.tar`
- Create: `src/features/ocr/vendor/ort/ort-wasm-simd-threaded.wasm`
- Create: `src/features/ocr/vendor/ort/ort-wasm-simd-threaded.mjs`
- Create: `src/generated/ocr-release.json`
- Create: `scripts/vendor-ocr-assets.mjs`
- Create: `scripts/verify-ocr-assets.mjs`
- Create: `scripts/check-ocr-build.mjs`
- Create: `scripts/assert-ocr-release.mjs`
- Create: `src-tauri/tauri.ocr.conf.json`
- Modify: `vite.config.ts`
- Modify: `package.json`
- Modify: `pnpm-lock.yaml`
- Modify: `src-tauri/Cargo.toml`

**Interfaces:**

```ts
export type OcrRuntimeAvailability =
  | { enabled: false; reason: "not_in_build" }
  | { enabled: true; createClient: () => Promise<OcrClient> };
```

```toml
[features]
default = []
ocr = ["dep:image", "dep:webp"]
```

- [ ] **Step 1: Write failing base/OCR bundle audits**

`vite.config.ts` adds a build-only Rollup plugin that emits `module-graph.json` from each output chunk's `modules` map and `resource-inventory.json` with normalized relative path, byte count, and SHA-256. `check-ocr-build.mjs --variant base|ocr` treats those two manifests plus `ocr-assets.lock.json` as the primary evidence. Base fails when its emitted graph contains a module ID from `@paddleocr/paddleocr-js`, `@techstark/opencv-js`, `onnxruntime-web`, `src/features/ocr/runtime/real.ts`, either OCR Worker, or when its resource inventory contains any locked model/ORT filename or hash. OCR fails when its graph lacks the exact pinned packages/Workers or its resource inventory lacks a locked asset. Start with an intentionally reachable import fixture to prove the graph check catches it, then remove that single fixture.

An auxiliary byte scan rejects remote model/CDN URLs and a unique test-only OCR sentinel, but ordinary strings such as `PP-OCR`, `.wasm`, `opencv`, `.sqlite3`, or `backup` are never standalone failures because conservative release metadata and application messages may legitimately contain them.

```powershell
pnpm build
node scripts/check-ocr-build.mjs --variant base --directory dist
```

- [ ] **Step 2: Lock and vendor the exact official resources**

Install the package and build helper:

```powershell
pnpm add @paddleocr/paddleocr-js@0.4.2 @techstark/opencv-js@4.12.0-release.1 onnxruntime-web@1.24.3
pnpm add -D cross-env@10.1.0
```

`ocr-assets.lock.json` must contain these verified inputs exactly:

```json
{
  "formatVersion": 1,
  "packages": [
    {
      "name": "@paddleocr/paddleocr-js",
      "version": "0.4.2",
      "integrity": "sha512-vpwSaFVKcpTaRaNXIXL7R76lyvGjqQ8K17d7L/gsugQZYkNfwMR+yesAkLwzZtXmQVdMhVGtQmqBAQNkjvQ3EQ=="
    },
    {
      "name": "@techstark/opencv-js",
      "version": "4.12.0-release.1",
      "integrity": "sha512-LtTaph9v/HqLPXEg3m1xs2h7QJh10pUpuDT0nj8g77lelWnTwwQrehtd+fXElLOdrkqc4Fea6Z/sJBvEJLYPfw=="
    },
    {
      "name": "onnxruntime-web",
      "version": "1.24.3",
      "integrity": "sha512-41dDq7fxtTm0XzGE7N0d6m8FcOY8EWtUA65GkOixJPB/G7DGzBmiDAnVVXHznRw9bgUZpb+4/1lQK/PNxGpbrQ=="
    }
  ],
  "assets": [
    {
      "logicalName": "PP-OCRv6_small_det",
      "url": "https://paddle-model-ecology.bj.bcebos.com/paddlex/official_inference_model/paddle3.0.0/PP-OCRv6_small_det_onnx_infer.tar",
      "relativePath": "models/PP-OCRv6_small_det_onnx_infer.tar",
      "byteLength": 9891840,
      "sha256": "d218f6fbf0f1c23d2161bd6ac7f5eaa6104fa89955c09290497e31008e2618e4"
    },
    {
      "logicalName": "PP-OCRv6_small_rec",
      "url": "https://paddle-model-ecology.bj.bcebos.com/paddlex/official_inference_model/paddle3.0.0/PP-OCRv6_small_rec_onnx_infer.tar",
      "relativePath": "models/PP-OCRv6_small_rec_onnx_infer.tar",
      "byteLength": 21319680,
      "sha256": "d267ab077a44a0eedb1ea8f8c542d263f211de8e9d7a029bf9fcfff7e5a88fb1"
    },
    {
      "logicalName": "ort-wasm-simd-threaded.wasm",
      "sourcePackage": "onnxruntime-web@1.24.3",
      "relativePath": "ort/ort-wasm-simd-threaded.wasm",
      "byteLength": 12361745,
      "sha256": "be0e129949062ad50290ef94683fac8be5bb6156f709e030b7a5f1661a2f6c17"
    },
    {
      "logicalName": "ort-wasm-simd-threaded.mjs",
      "sourcePackage": "onnxruntime-web@1.24.3",
      "relativePath": "ort/ort-wasm-simd-threaded.mjs",
      "byteLength": 24274,
      "sha256": "5687566b1bc1c8cf628d76c2ddb16b2a3b81a7997273d4666564880495088e57"
    }
  ]
}
```

The vendor script downloads only the two locked official model URLs and copies only the two locked ORT files resolved through pnpm. It writes to unique temp files, verifies size/hash, then publishes each new target without overwrite. A mismatch stops; it never updates the lock automatically.

The dependency audit proves the lockfile has exactly the three package versions/integrities above and that PaddleOCR resolves the same root `onnxruntime-web` instance. The locked OpenCV package ships its runtime in the bundled `dist/opencv.js`; PaddleOCR imports that code into its Worker and there is no separate OpenCV URL. The OCR build audit therefore requires locally bundled OpenCV module bytes, one emitted Paddle Worker, one emitted preprocessing Worker, and the four locked model/ORT assets. It rejects a second OpenCV/ORT version, any network OpenCV request, and every model/CDN fallback URL.

- [ ] **Step 3: Implement compile-time alias separation**

In `vite.config.ts`, resolve `@ocr-runtime` to `disabled.ts` when `VITE_OCR_ENABLED !== "true"`, otherwise to `real.ts`. Only `real.ts` may import PaddleOCR, the tar URLs, WASM URLs, or its Worker path. Both modules satisfy the same `OcrRuntimeAvailability` type.

Use scripts:

```json
{
  "scripts": {
    "build": "cross-env VITE_OCR_ENABLED=false tsc -b && cross-env VITE_OCR_ENABLED=false vite build",
    "build:ocr:dev": "pnpm ocr:verify-assets && cross-env VITE_OCR_ENABLED=true tsc -b && cross-env VITE_OCR_ENABLED=true vite build",
    "build:ocr:release": "node scripts/assert-ocr-release.mjs && pnpm ocr:verify-assets && cross-env VITE_OCR_ENABLED=true tsc -b && cross-env VITE_OCR_ENABLED=true vite build",
    "ocr:vendor-assets": "node scripts/vendor-ocr-assets.mjs",
    "ocr:verify-assets": "node scripts/verify-ocr-assets.mjs",
    "ocr:check-base": "node scripts/check-ocr-build.mjs --variant base --directory dist",
    "ocr:check-release": "node scripts/check-ocr-build.mjs --variant ocr --directory dist",
    "tauri:build:ocr": "tauri build --config src-tauri/tauri.ocr.conf.json --features ocr"
  }
}
```

`src-tauri/tauri.ocr.conf.json` is a merge config whose `build.beforeBuildCommand` is `pnpm build:ocr:release`; the base `tauri.conf.json` continues to run `pnpm build`. This prevents Tauri from rebuilding the OCR frontend with the base command.

Before measurement, create `src/generated/ocr-release.json` exactly as:

```json
{
  "enabled": false,
  "model": "PP-OCRv6_small",
  "schemaVersion": 1,
  "reportSha256": null,
  "failedGates": ["not_measured"]
}
```

Set Vite release source maps to false so package source maps are not shipped or counted.

Create the conservative `assert-ocr-release.mjs` in this task. It strict-parses the release JSON and exits nonzero with stable code `ocr_gate_not_measured` for the initial value; other disabled decisions return `ocr_gate_failed:<sorted gate ids>`. This makes `pnpm tauri:build:ocr` intentionally gate-closed immediately, rather than failing because a script is missing. A script test asserts the exact initial error.

- [ ] **Step 4: Prove first offline initialization has no network fallback**

In the real runtime pass explicit local model asset URLs and set `ortOptions.wasmPaths` to the explicit bundled directory containing only the locked `ort-wasm-simd-threaded.mjs`/`.wasm` pair; never rely on PaddleOCR defaults. Set `numThreads: 1`, which disables multi-threading even though ONNX Runtime 1.24.3 retains `threaded` in the sole standard WASM artifact filename. The first-run WebView2 proof must record `crossOriginIsolated === false`, no `SharedArrayBuffer` requirement, and successful requests for exactly the locked `.mjs`/`.wasm` pair without 404. A fresh WebView2 process records all resource URLs while a fetch guard and CSP reject every remote URL; the test also proves OpenCV causes no resource fetch because it is bundled module code.

```powershell
pnpm ocr:vendor-assets
pnpm ocr:verify-assets
pnpm build
pnpm ocr:check-base
pnpm build:ocr:dev
pnpm ocr:check-release
```

- [ ] **Step 5: Commit the conditional build**

```powershell
git add src/config/features.ts src/features/ocr/runtime src/features/ocr/vendor src/generated/ocr-release.json scripts/vendor-ocr-assets.mjs scripts/verify-ocr-assets.mjs scripts/check-ocr-build.mjs scripts/assert-ocr-release.mjs vite.config.ts package.json pnpm-lock.yaml src-tauri/tauri.ocr.conf.json src-tauri/Cargo.toml src-tauri/Cargo.lock
git diff --cached --check
git commit -m "build: add fully offline conditional OCR runtime"
```

### Task 2: Recognize Validated Images in a Reused Worker and Let Users Correct Text

**Files:**

- Create: `src/features/ocr/model/inputValidation.ts`
- Create: `src/features/ocr/model/inputValidation.test.ts`
- Create: `src/features/ocr/model/result.ts`
- Create: `src/features/ocr/runtime/inputWorkerProtocol.ts`
- Create: `src/features/ocr/runtime/input.worker.ts`
- Create: `src/features/ocr/runtime/inputWorkerClient.ts`
- Create: `src/features/ocr/runtime/inputWorkerClient.test.ts`
- Create: `src/features/ocr/runtime/paddleClient.ts`
- Create: `src/features/ocr/runtime/paddleClient.test.ts`
- Create: `src/features/ocr/components/ImageInputPanel.tsx`
- Create: `src/features/ocr/components/OcrReviewPanel.tsx`
- Create: `src/features/ocr/components/OcrReviewPanel.test.tsx`
- Modify: `src/features/exhibitions/pages/AddExhibitionPage.tsx`
- Modify: `src/features/extraction/components/ExhibitionReviewStep.tsx`

**Interfaces:**

```ts
export type SupportedImageMime = "image/png" | "image/jpeg" | "image/webp";

export type OcrLine = {
  text: string;
  score: number;
  polygon: Array<[number, number]>;
  lowConfidence: boolean;
};

export type OcrResult = {
  text: string;
  lines: OcrLine[];
  metrics: { detMs: number; recMs: number; totalMs: number };
};

export type OcrProgressPhase =
  | "validating"
  | "preprocessing"
  | "initializing"
  | "recognizing";

export type OcrProgress = { requestId: string; phase: OcrProgressPhase };

export interface OcrClient {
  initialize(): Promise<void>;
  recognize(
    blob: Blob,
    requestId: string,
    onProgress: (progress: OcrProgress) => void,
  ): Promise<OcrResult>;
  dispose(): Promise<void>;
}

export interface InputWorkerClient {
  preprocess(
    bytes: ArrayBuffer,
    declaredMime: SupportedImageMime,
    requestId: string,
  ): Promise<{ image: ImageBitmap; width: number; height: number }>;
  dispose(): void;
}
```

- [ ] **Step 1: Write failing byte/magic/dimension boundary tests**

Test valid PNG/JPEG/WebP magic, declared MIME mismatch, corrupted data, 25 MiB exact/plus-one, side 12,000/12,001, 40,000,000 pixels/plus-one, and OCR work resize at side 4,096/4,097.

The main thread may perform only byte-length and magic/MIME checks. It transfers the original `ArrayBuffer` to `input.worker.ts`; that Worker alone uses `createImageBitmap`, checks decoded width/height/pixels, and uses `OffscreenCanvas` to make the no-upscale 4,096-side work image. It transfers the resulting `ImageBitmap` back without pixel-array copying. The complete validation order is fixed:

```text
byte length -> magic/MIME -> decode -> dimensions/pixels -> optional OCR work copy
```

Tests prove the original buffer becomes detached after transfer, decode/resize never calls DOM canvas APIs, stale worker responses are ignored, and a Worker lacking `createImageBitmap` or `OffscreenCanvas` returns `ocr_environment_unsupported` rather than falling back to heavy main-thread decoding. The real Windows gate in Task 4 decides whether this remains responsive enough for release.

Run:

```powershell
pnpm test:run src/features/ocr/model/inputValidation.test.ts
```

- [ ] **Step 2: Implement one reusable PaddleOCR worker client**

Create one input Worker and one PaddleOCR instance per app lifetime. Pass the already decoded/resized `ImageBitmap` to `ocr.predict(imageBitmap)` so Paddle's documented browser-input normalization never sees the original 25 MiB/40 MP image:

```ts
const ocr = await PaddleOCR.create({
  lang: "ch",
  ocrVersion: "PP-OCRv6",
  textDetectionModelName: "PP-OCRv6_small_det",
  textDetectionModelAsset: { url: DET_MODEL_URL },
  textRecognitionModelName: "PP-OCRv6_small_rec",
  textRecognitionModelAsset: { url: REC_MODEL_URL },
  worker: true,
  ortOptions: {
    backend: "wasm",
    wasmPaths: LOCAL_ORT_DIRECTORY_URL,
    numThreads: 1,
    simd: true
  }
});
```

Keep this instance for subsequent images. A monotonically increasing request ID makes stale results ignorable. Set `lowConfidence = score < 0.75`; this is a warning, not a blocker.

- [ ] **Step 3: Test and implement paste/file UI without extra Tauri permissions**

Use browser `paste` events and `<input type="file" accept="image/png,image/jpeg,image/webp" multiple>`. Show original previews, the current phase text from `OcrProgress` (`校验图片` / `处理图片` / `初始化本地识别` / `识别文字`), an indeterminate activity indicator rather than a fabricated percentage, recognized lines, low-confidence highlighting, and one editable combined text area. OCR failure keeps the image preview and offers retry, remove, or manual text entry.

```tsx
expect(screen.getByLabelText("OCR 文字")).toHaveValue(correctedText);
expect(screen.getByText("低置信度")).toBeVisible();
```

- [ ] **Step 4: Prove DeepSeek sees only corrected text**

After the user edits OCR text and clicks analysis, assert `analyzeExhibitionText` receives that string exactly. Search its mocked request arguments for PNG/JPEG/WebP magic and assert none occur. Image objects remain in the local add-flow state only.

- [ ] **Step 5: Verify and commit**

```powershell
pnpm test:run src/features/ocr src/features/extraction/components/ExhibitionReviewStep.test.tsx
pnpm build:ocr:dev
git add src/features/ocr/model src/features/ocr/runtime/paddleClient.ts src/features/ocr/runtime/paddleClient.test.ts src/features/ocr/components src/features/exhibitions/pages/AddExhibitionPage.tsx src/features/extraction/components/ExhibitionReviewStep.tsx
git diff --cached --check
git commit -m "feat: add local PP-OCRv6 correction workflow"
```

### Task 3: Stage Raw Images and Persist Only Confirmed WebP Attachments

**Files:**

- Create: `src-tauri/src/domain/attachment.rs`
- Create: `src-tauri/src/services/image_drafts.rs`
- Create: `src-tauri/src/services/attachment_store.rs`
- Create: `src-tauri/src/services/orphan_quarantine.rs`
- Create: `src-tauri/src/commands/attachments.rs`
- Create: `src-tauri/tests/image_drafts.rs`
- Create: `src-tauri/tests/attachment_persistence.rs`
- Create: `src/features/ocr/testing/RawIpcHarness.tsx`
- Create: `e2e/ocr/wdio.conf.ts`
- Create: `e2e/ocr/raw-ipc.e2e.ts`
- Create: `src-tauri/tauri.ocr-test.conf.json`
- Create: `scripts/prepare-ocr-webdriver.mjs`
- Create: `scripts/run-ocr-native-tests.ps1`
- Create: `src/features/ocr/api/imageDrafts.ts`
- Create: `src/features/ocr/api/imageDrafts.test.ts`
- Create: `src/features/ocr/components/StoredAttachmentImage.tsx`
- Modify: `src-tauri/src/services/exhibitions.rs`
- Modify: `src-tauri/src/db/exhibition_repository.rs`
- Modify: `src-tauri/src/commands/exhibitions.rs`
- Modify: `src-tauri/src/commands/mod.rs`
- Modify: `src-tauri/src/lib.rs`
- Modify: `src-tauri/src/state.rs`
- Modify: `src-tauri/Cargo.toml`
- Modify: `package.json`
- Modify: `pnpm-lock.yaml`
- Modify: `src/app/router.tsx`
- Modify: `src/features/extraction/components/ExhibitionReviewStep.tsx`
- Modify: `src/features/exhibitions/pages/ExhibitionDetailPage.tsx`

**Interfaces:**

```rust
#[tauri::command(async)]
pub fn stage_source_image(
    request: tauri::ipc::Request<'_>,
    state: State<'_, AppState>,
) -> Result<ImageDraftDto, CommandErrorDto>;

#[tauri::command]
pub async fn discard_source_image_draft(
    state: State<'_, AppState>,
    draft_id: Uuid,
) -> Result<(), CommandErrorDto>;

#[tauri::command]
pub async fn read_exhibition_attachment(
    state: State<'_, AppState>,
    attachment_id: Uuid,
) -> Result<tauri::ipc::Response, CommandErrorDto>;

pub trait DurableFs: Send + Sync {
    fn create_same_volume_temp(&self, final_path: &Path) -> Result<PendingFile, FsError>;
    fn write_flush_close(&self, pending: PendingFile, bytes: &[u8]) -> Result<ClosedTemp, FsError>;
    fn reopen_and_verify(&self, temp: ClosedTemp, expected_sha256: [u8; 32]) -> Result<VerifiedTemp, FsError>;
    fn publish_new_write_through(&self, temp: VerifiedTemp, final_path: &Path) -> Result<(), FsError>;
    fn delete_one_file(&self, exact_path: &Path) -> Result<(), FsError>;
}

pub struct ImageDraftReservation;

impl ImageDraftRegistry {
    pub fn reserve_many(
        &self,
        draft_ids: &[Uuid],
        operation_id: Uuid,
    ) -> Result<ImageDraftReservation, DraftError>;
}

impl ImageDraftReservation {
    pub fn drafts(&self) -> &[ReservedImageDraft];
    pub fn consume_after_database_commit(self);
}
```

The frontend calls `invoke("stage_source_image", uint8Array, { headers: { "X-Declared-Mime": mime } })`, so image bytes use a raw Tauri body rather than a JSON number array. Tauri's `#[tauri::command(async)]` on this non-`async fn` runs the synchronous body on its command threadpool. The function matches `InvokeBody::Raw`, validates/copies the header and bounded bytes immediately, never stores the borrowed `Request<'_>`, and completes staging without any borrow crossing an `.await`.

- [ ] **Step 1: Write failing draft lifecycle and raw-body tests**

First add a minimal raw command/compiler spike and run `cargo check --manifest-path src-tauri/Cargo.toml --features ocr`; this locks the exact `Request<'_>` API for the pinned Tauri release before writing the service. Then test MIME header requirement, raw body requirement, all image limits, one opaque UUID response, zero database rows, explicit discard, and crash-left staging files. A draft filename is generated by Rust and never derived from the user filename.

```powershell
cargo check --manifest-path src-tauri/Cargo.toml --features ocr
cargo test --manifest-path src-tauri/Cargo.toml --features ocr --test image_drafts
```

Expected: fail because raw image staging and its command boundary do not exist.

- [ ] **Step 2: Implement non-formal staging**

Write each raw image to a unique `staging/draft-image-<uuid>.bin` with `create_new`, close/flush/reopen/hash, and register the draft in memory with state `available`. On normal cancel, delete that one explicit draft file. On startup, only after the active database passes Schema compatibility, `integrity_check`, and `foreign_key_check`, valid direct regular non-reparse unclaimed draft files are moved one by one into a unique app-root `quarantine/draft-<uuid>/` inventory. They are never treated as formal attachments. Quarantine keeps entries 30 days; later cleanup reads the inventory, removes each exact file individually, and removes an empty directory non-recursively.

- [ ] **Step 3: Write the durability failure matrix before the encoder**

Inject failures at:

```text
draft read
decode/validation
WebP encode
temp write
FlushFileBuffers
reopen/hash verify
publish-new rename
SQLite transaction
explicit compensation delete
```

At every point, assert no database attachment references an unverified/unpublished file and no partial Exhibition is committed.

- [ ] **Step 4: Implement immutable WebP publication and transactional metadata**

For every confirmed draft, Rust repeats magic/size/dimension/pixel checks, downsizes to maximum side 2,560 without upscaling, converts to RGBA, and encodes using `webp::Encoder` quality `85.0`. Decoding/re-encoding strips EXIF. Compute SHA-256 over final WebP bytes.

For each final WebP, `DurableFs` creates a unique temp beside the final path on the same volume with no-follow/create-new semantics, writes bytes, calls `FlushFileBuffers`, closes, reopens as a regular non-reparse file, checks length/hash/decode, then calls Windows `MoveFileExW` with `MOVEFILE_WRITE_THROUGH` and without `MOVEFILE_REPLACE_EXISTING`. Destination existence is an error. Only after every file is durably published does one SQLite transaction write Exhibition plus all `exhibition_attachments` rows. On transaction failure, delete only the explicit files created by this operation; failed cleanup becomes a safe warning and startup quarantine candidate.

Before publication, enforce the formal dataset limits: database snapshot estimate ≤512 MiB, attachments ≤9,998, each final file ≤25 MiB, and database plus all attachment bytes ≤2 GiB.

- [ ] **Step 5: Integrate confirmation, cancel, and secure read**

The review state contains only draft UUIDs. `确认保存` passes them in `sourceImageDraftIds`; cancel calls explicit discard for each. Under the already-held global write permit, the create service atomically reserves all drafts as `available -> reserved(operationId)` before reading any. Missing, duplicate, consumed, or concurrently reserved IDs reject the whole set. Any failure before database commit drops the reservation and restores every matching draft to `available`; a successful commit infallibly transitions them to `consumed`, after which raw draft deletion is best-effort and any crash-left raw file is quarantined on next safe startup. Formal files that were published before a failed transaction are likewise found only after database verification and moved individually to 30-day quarantine. This makes rapid double-save and partial multi-image failure deterministic.

Attachment read first looks up metadata by ID in SQLite, validates direct `UUID.webp`, verifies it remains under the active generation attachment root and is a regular non-reparse file, then returns raw bytes. The frontend creates/revokes a Blob URL.

All Rust attachment/domain/service modules, command imports, `generate_handler!` entries, and optional `image`/`webp` dependencies are guarded by `#[cfg(feature = "ocr")]`; the base binary registers no image command. Add exact dev dependencies `@wdio/cli`, `@wdio/local-runner`, `@wdio/mocha-framework`, `@wdio/spec-reporter`, `@wdio/globals`, and `webdriverio` at `9.27.1`, `@wdio/tauri-service@1.2.0`, `tsx@4.23.1`, and `@types/mocha@10.0.10`. The service uses `driverProvider: "official"`; no WDIO Rust plugin enters the app. `prepare-ocr-webdriver.mjs` installs/verifies exact `tauri-driver 2.0.6` with `cargo install tauri-driver --version '=2.0.6' --locked`, then lets the service download a Microsoft EdgeDriver matching the currently detected WebView2 runtime. The matched runtime/driver versions are cached and revalidated before every native run rather than hard-coded.

`tauri.ocr-test.conf.json` uses identifier `app.exhibitionnote.ocr-ipc-test`, no bundle, and `beforeBuildCommand: "pnpm build:ocr:native-test"`. That exact script sets `VITE_OCR_ENABLED=true`, `VITE_OCR_NATIVE_TEST=true`, and a dedicated `dist-ocr-native-test` outDir. `run-ocr-native-tests.ps1` prepares the matching driver, sets a dedicated `CARGO_TARGET_DIR`, runs `tauri build --debug --config src-tauri/tauri.ocr-test.conf.json --features ocr --no-bundle`, then invokes the fixed WDIO spec against the returned binary path. The frontend exposes `RawIpcHarness` only in this test build; the production route graph cannot reach it.

```json
{
  "scripts": {
    "build:ocr:native-test": "pnpm ocr:verify-assets && cross-env VITE_OCR_ENABLED=true VITE_OCR_NATIVE_TEST=true VITE_OUT_DIR=dist-ocr-native-test tsc -b && cross-env VITE_OCR_ENABLED=true VITE_OCR_NATIVE_TEST=true VITE_OUT_DIR=dist-ocr-native-test vite build"
  }
}
```

`raw-ipc.e2e.ts` uses the official provider to drive that actual Tauri/WebView2 binary—not a browser mock—and proves `Uint8Array` bytes plus `X-Declared-Mime` arrive unchanged, a JSON array/object body is rejected, and `read_exhibition_attachment` returns bytes that the page converts to a Blob with the expected MIME/hash. The driver process uses the test identifier's app-data root and never touches personal data.

- [ ] **Step 6: Verify and commit**

```powershell
cargo test --manifest-path src-tauri/Cargo.toml --features ocr --test image_drafts --test attachment_persistence
cargo check --manifest-path src-tauri/Cargo.toml
cargo test --manifest-path src-tauri/Cargo.toml
powershell -NoProfile -ExecutionPolicy Bypass -File scripts/run-ocr-native-tests.ps1 -Spec raw-ipc
pnpm test:run src/features/ocr/api/imageDrafts.test.ts src/features/extraction/components/ExhibitionReviewStep.test.tsx
pnpm verify
git add src-tauri/src/domain/attachment.rs src-tauri/src/services/image_drafts.rs src-tauri/src/services/attachment_store.rs src-tauri/src/services/orphan_quarantine.rs src-tauri/src/services/exhibitions.rs src-tauri/src/db/exhibition_repository.rs src-tauri/src/commands/attachments.rs src-tauri/src/commands/exhibitions.rs src-tauri/src/commands/mod.rs src-tauri/src/lib.rs src-tauri/src/state.rs src-tauri/tests/image_drafts.rs src-tauri/tests/attachment_persistence.rs src-tauri/Cargo.toml src-tauri/Cargo.lock src-tauri/tauri.ocr-test.conf.json src/features/ocr/api src/features/ocr/testing/RawIpcHarness.tsx src/features/ocr/components/StoredAttachmentImage.tsx src/features/extraction/components/ExhibitionReviewStep.tsx src/features/exhibitions/pages/ExhibitionDetailPage.tsx src/app/router.tsx e2e/ocr/wdio.conf.ts e2e/ocr/raw-ipc.e2e.ts scripts/prepare-ocr-webdriver.mjs scripts/run-ocr-native-tests.ps1 package.json pnpm-lock.yaml
git diff --cached --check
git commit -m "feat: persist only confirmed source images durably"
```

### Task 4: Measure the OCR Release Gate and Produce the Build Decision

**Files:**

- Create: `benchmarks/ocr/corpus.lock.json`
- Create: `benchmarks/ocr/scoring.ts`
- Create: `benchmarks/ocr/scoring.test.ts`
- Create: `benchmarks/ocr/wdio.conf.ts`
- Create: `benchmarks/ocr/tsconfig.json`
- Create: `benchmarks/ocr/specs/ocr-hot.e2e.ts`
- Create: `benchmarks/ocr/specs/ocr-cold.e2e.ts`
- Create: `benchmarks/ocr/specs/ocr-offline.e2e.ts`
- Create: `benchmarks/ocr/support/observations.ts`
- Create: `scripts/run-ocr-gate.mjs`
- Modify: `scripts/prepare-ocr-webdriver.mjs`
- Create: `docs/quality/ocr-gate-report.md`
- Create: `docs/quality/ocr-gate-report.json`
- Create: `src-tauri/tauri.ocr-benchmark.conf.json`
- Modify: `src/generated/ocr-release.json`
- Modify: `src/features/settings/components/GeneralSettingsForm.tsx`
- Modify: `package.json`
- Modify: `.gitignore`
- Modify: `docs/superpowers/plans/2026-07-31-exhibition-note-core-mvp-index.md`

**Interfaces:**

```json
{
  "enabled": false,
  "model": "PP-OCRv6_small",
  "schemaVersion": 1,
  "reportSha256": null,
  "failedGates": ["not_measured"]
}
```

Task 1 commits exactly this conservative unmeasured value. After the benchmark, `reportSha256` is the lowercase SHA-256 of canonical `ocr-gate-report.json`; `failedGates` contains only failed gate IDs from `accuracy`, `hot_speed`, `cold_speed`, `resource_size`, `main_thread_response`, and `long_task`. An enabled result requires a non-null hash, an empty array, a complete native observation inventory, and matching runtime/driver evidence.

```ts
export type NativeOcrObservation = {
  runId: string;
  processId: number;
  corpusId: string;
  mode: "accuracy" | "hot" | "cold";
  initializationMs: number | null;
  recognitionWallMs: number | null;
  heartbeatDelaysMs: number[];
  longTasksMs: number[];
  resourceUrls: string[];
  webView2Version: string;
  edgeDriverVersion: string;
  tauriDriverVersion: "2.0.6";
};
```

- [ ] **Step 1: Build and lock a representative local corpus**

Place at least 30 real exhibition screenshots in ignored `benchmarks/ocr/corpus.local/`. `corpus.lock.json` records each exact filename, SHA-256, byte count, decoded dimensions, category tags, and human gold fields for name, dates, venue, address, opening hours, and ticket price. Categories must cover plain text, complex background, vertical layout, small text, low resolution, and mixed Chinese/English. At least ten entries must be tagged `typical`, decode to exactly 1920x1080, and be at most 5 MiB. The runner refuses a missing file, changed hash/metadata, fewer than 30 images, fewer than ten typical images, or a missing required category.

- [ ] **Step 2: Write scoring and percentile tests first**

Normalization is Unicode NFC, full/half-width normalization, and whitespace normalization. Score only gold fields explicitly present in the image. Micro accuracy is total correct fields divided by total present fields. P95 uses nearest-rank `sorted[ceil(0.95 * n) - 1]` and reports every raw observation. Tests fix empty-input rejection and samples of size 1, 19, 20, and 50 so percentile math cannot silently change.

```powershell
pnpm test:run benchmarks/ocr/scoring.test.ts
```

- [ ] **Step 3: Build and drive the real optimized Tauri/WebView2 benchmark**

`tauri.ocr-benchmark.conf.json` changes the identifier to `app.exhibitionnote.ocr-benchmark`, disables bundling, points `beforeBuildCommand` at `build:ocr:benchmark`, and writes frontend/Rust output to dedicated benchmark directories. It builds the same release-optimized OCR code with `VITE_OCR_ENABLED=true` while deliberately bypassing only the not-yet-earned release assertion; it cannot produce the real product installer. The official `tauri-driver` provider launches that binary in a real Windows WebView2 process. It uses no embedded test plugin and drives stable production UI controls, uploads corpus files through the real file input, reads the OCR review text, and always cancels without confirming a record.

`wdio.conf.ts` fixes `runner: "local"`, `maxInstances: 1`, `browserName: "tauri"`, `driverProvider: "official"`, `tauriDriverPort: 4444`, the dedicated release binary path, `autoInstallTauriDriver: false`, `startTimeout: 60_000`, and `commandTimeout: 120_000`. `prepare-ocr-webdriver.mjs` is the only online preparation step allowed to set `autoDownloadEdgeDriver: true`; it verifies the downloaded Microsoft EdgeDriver major/build matches `tauri::webview_version()`. Measurement runs set it false and hard-fail on a mismatch. Record WebView2 runtime, `navigator.userAgent`, WebDriver capabilities, EdgeDriver, and `tauri-driver 2.0.6`; never freeze the Evergreen WebView2 version in source.

Before selecting a file, the spec installs a buffered `PerformanceObserver` for `longtask` and a 16 ms `MessageChannel` heartbeat that records callback delay. The accuracy/hot spec uses one WebView2 process and reused OCR Worker. It performs one unmeasured warm-up, then five measured OCR calls for each of the ten-or-more typical images, giving at least 50 hot observations. It also performs one OCR pass for every corpus image and feeds that uncorrected recognized text to the Plan 04 DeepSeek client. Before this network/cost-bearing pass, tell the user that it makes one logical extraction call per corpus image, with the already-defined single retry possible, and wait for approval. The request is fixed at `temperature: 0`; report request ID, candidate hash, model, system fingerprint, and attempt count so reruns remain auditable.

`run-ocr-gate.mjs` launches the cold spec in 20 separate WDIO lifecycles. Each lifecycle starts and exits a new app/WebView2 process and creates a new Paddle Worker/session, uses typical images round-robin, and records initialization from `PaddleOCR.create/initialize` start to ready. It does not kill all WebView2 processes; the service closes only its tracked process and a leftover tracked PID fails the run. Results go to ignored `benchmarks/ocr/results.local/<run-id>/`; the script keeps an explicit inventory and atomically composes the two formal reports without granting the app arbitrary filesystem access.

- [ ] **Step 4: Apply the six non-negotiable gates**

All must pass:

```text
core-field micro accuracy >= 90%
1920x1080 and <=5 MiB hot recognition P95 <= 2,000 ms
cold initialization P95 <= 5,000 ms
unpacked OCR resource increment <= 80 MiB
main-thread response P95 <= 100 ms
no main-thread task > 200 ms
```

The hot P95 uses all 50-or-more measured typical observations; the cold P95 uses exactly the 20 independent-process observations. Main-thread response P95 uses all heartbeat delays captured during accuracy, hot, and cold OCR work, and the long-task gate considers every recorded entry from those same windows. A missing/empty metric is a failed gate, never a pass.

Resource size is not a directory-name diff. The build plugin starts at the real OCR runtime, input Worker, and Paddle Worker module IDs, walks their emitted static/dynamic import reachability, and adds the four exact locked model/ORT assets. Any chunk mixing OCR and base modules is conservatively counted in full. The report lists each unique emitted path, byte count, SHA-256, and root reason, proves no counted hash/path appears in the base resource inventory, and sums this exact OCR-only set; locally bundled OpenCV code is therefore counted through its reachable chunk. The gate passes only when the sum is at most 83,886,080 bytes (80 MiB).

`ocr-offline.e2e.ts` starts a fresh WebView2 process after driver preparation, verifies a remote nonce request cannot succeed, initializes OCR, and requires the resource log to contain exactly the local model archives and locked ORT `.mjs`/`.wasm` pair with no remote or missing request. It also asserts `crossOriginIsolated === false`, `numThreads === 1`, and no OpenCV resource fetch. Run it once with Windows network disconnected; reconnect only for the approved DeepSeek accuracy pass.

`run-ocr-gate.mjs` validates the native inventories and always atomically writes both measured reports plus `ocr-release.json`; any infrastructure error becomes a named failed gate with evidence, not a partial enabled decision. It writes `enabled: true` only if all six gates pass. `assert-ocr-release.mjs` strict-parses the canonical JSON report, recomputes its hash and all six decisions, and exits nonzero unless the stored flag/hash agree. Base builds never call that assertion.

Add the release-only scripts at this step:

```json
{
  "scripts": {
    "build:ocr:benchmark": "pnpm ocr:verify-assets && cross-env VITE_OCR_ENABLED=true VITE_OUT_DIR=dist-ocr-benchmark tsc -b && cross-env VITE_OCR_ENABLED=true VITE_OUT_DIR=dist-ocr-benchmark vite build",
    "benchmark:ocr:driver-prepare": "node scripts/prepare-ocr-webdriver.mjs --download-matching-edge-driver",
    "benchmark:ocr:build": "cross-env CARGO_TARGET_DIR=src-tauri/target/ocr-benchmark tauri build --config src-tauri/tauri.ocr-benchmark.conf.json --features ocr --no-bundle",
    "benchmark:ocr:offline": "cross-env PREPARE_DRIVER=false wdio run benchmarks/ocr/wdio.conf.ts --suite offline",
    "benchmark:ocr:webdriver": "cross-env PREPARE_DRIVER=false wdio run benchmarks/ocr/wdio.conf.ts --suite hot",
    "benchmark:ocr": "node scripts/run-ocr-gate.mjs",
    "build:ocr:release": "node scripts/assert-ocr-release.mjs && pnpm ocr:verify-assets && cross-env VITE_OCR_ENABLED=true tsc -b && cross-env VITE_OCR_ENABLED=true vite build"
  }
}
```

- [ ] **Step 5: Audit both possible outcomes**

```powershell
pnpm benchmark:ocr:driver-prepare
pnpm benchmark:ocr:build
pnpm benchmark:ocr:offline
pnpm benchmark:ocr
pnpm build
pnpm ocr:check-base
```

If disabled, verify the image entry is absent and the base bundle contains none of the forbidden OCR assets. If enabled:

```powershell
pnpm build:ocr:release
pnpm ocr:check-release
pnpm tauri:build:ocr
```

The offline suite must complete before the network/cost-bearing run. If the user does not approve the corpus calls or cannot supply the locked corpus, keep `enabled: false` with `not_measured` and continue the base MVP; do not manufacture an enabled report.

- [ ] **Step 6: Commit the measured decision**

```powershell
git add benchmarks/ocr/corpus.lock.json benchmarks/ocr/scoring.ts benchmarks/ocr/scoring.test.ts benchmarks/ocr/wdio.conf.ts benchmarks/ocr/tsconfig.json benchmarks/ocr/specs benchmarks/ocr/support scripts/run-ocr-gate.mjs scripts/prepare-ocr-webdriver.mjs docs/quality/ocr-gate-report.md docs/quality/ocr-gate-report.json src-tauri/tauri.ocr-benchmark.conf.json src/generated/ocr-release.json src/features/settings/components/GeneralSettingsForm.tsx package.json .gitignore docs/superpowers/plans/2026-07-31-exhibition-note-core-mvp-index.md
git diff --cached --check
git commit -m "test: gate OCR release on measured quality"
```

Do not add `corpus.local` image binaries unless the user explicitly approves each source and repository inclusion.

## Plan Acceptance Criteria

- [ ] Base build contains no OCR package code, model, WASM, OpenCV, or Worker bytes.
- [ ] OCR build loads PP-OCRv6 small and ORT assets locally with all network access blocked.
- [ ] PNG/JPEG/WebP input limits, stale results, low-confidence warnings, correction UI, and OCR failure fallback are tested.
- [ ] DeepSeek receives corrected OCR text only and never receives image bytes.
- [ ] Cancelled reviews leave no formal attachment or database row; confirmed images survive app/computer restart as verified WebP.
- [ ] Attachment file/metadata hashes and dimensions agree, and failure injection never creates a visible dangling reference.
- [ ] The gate report contains at least 30 locked images and measured accuracy, cold/hot speed, responsiveness, and resource size.
- [ ] OCR is included only when every threshold passes; otherwise the base MVP proceeds with the image entry hidden.
