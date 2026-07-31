# ExhibitionNote 核心 MVP 设计规格

- 日期：2026-07-31
- 状态：设计章节已确认，规格待最终审阅
- 目标平台：Windows 本地桌面应用

## 1. 项目目标

ExhibitionNote 是一个仅供个人使用的 Windows 本地展览管理应用。用户可以粘贴展览介绍文字、粘贴截图或选择图片，应用将文字整理为结构化展览信息。用户必须检查并明确确认后，数据才会写入本地数据库。已保存的展览可在列表和日历中查看。

核心 MVP 分为“必须交付的基础闭环”和“通过质量门槛后启用的 OCR 增强”。基础闭环不依赖图片；OCR 增强复用同一套确认、保存与日历流程。图片能力未通过第 6.4 节门槛时，发布包隐藏图片入口，并在发行说明中明确标记，但不阻塞基础闭环交付。

整体目标闭环如下：

1. 输入文字或手动填写；OCR 增强启用时也可输入图片。
2. OCR 增强启用时，图片在本机完成 OCR。
3. DeepSeek 将文字整理为结构化候选。
4. 用户修改并确认。
5. SQLite 保存正式数据和附件元数据，图片文件保存在应用专属附件目录。
6. FullCalendar 展示多个展览的展期。
7. 自动备份，并支持 JSON、CSV 与完整数据包导入导出。

## 2. 核心原则

- SQLite 是结构化业务状态和附件关联关系的唯一可信来源；完整的正式数据集由数据库及其引用的不可变附件文件共同组成。没有数据库记录的文件不是正式附件，记录引用的文件缺失则属于完整性错误。
- React 不直接执行 SQL、访问密钥或操作任意文件。
- Rust 后端负责持久化、网络、文件、备份和最终业务校验。
- LLM 与 OCR 都只生成候选，不能直接创建 Exhibition。
- 用户取消、关闭确认页或遇到任何校验错误时，正式数据库和正式附件目录不得发生变化。
- 所有正式保存的数据和图片在关闭应用、重启应用及重启电脑后仍然存在。
- 文件系统中的正式数据统一采用“同卷临时写入 → 关闭并刷盘 → 重开校验 → write-through 原子发布 → 最后持久化引用”的耐久顺序。
- 手动录入不依赖网络；只有 DeepSeek 分析需要联网。
- 核心 MVP 不包含 VisitPlan、`.ics` 或 Microsoft Graph。

## 3. MVP 范围

### 3.1 必须包含

- Windows 单用户本地应用，无账号、服务器或云同步。
- 手动创建、编辑、查看、搜索、归档、取消归档和删除展览。
- 文字粘贴输入。
- DeepSeek JSON Output 提取展览字段。
- Zod 校验和 Rust 领域校验。
- 用户确认门禁。
- FullCalendar 月历和展览日期范围展示。
- 日期未知展览的独立列表。
- SQLite 迁移、自动与手动备份、从备份恢复和完整性检查。
- JSON、CSV 和完整数据包导入导出；OCR 能力启用时，完整数据包同时保留图片。
- DeepSeek API Key、模型、时区和备份设置。
- 脱敏日志和可理解的错误提示。

### 3.2 通过发布门槛后启用

- 剪贴板截图粘贴及 PNG、JPEG、WebP 文件选择。
- 本地 OCR、识别置信度展示和 OCR 文本手动修正。
- 图片长期副本、附件备份及完整数据包中的图片往返。

### 3.3 不包含

- VisitPlan 和实际参观日期安排。
- `.ics` 文件生成。
- Outlook 或其他日历自动同步。
- Microsoft Graph、OAuth 和 Outlook eventId。
- Supabase、云同步、多设备、多用户或协作。
- 网页抓取、浏览器插件、PDF 解析和相机拍摄。
- 地图、路线、天气、购票、提醒和推荐。
- 多场馆、多段展期、分星期开放时间和票种的完整结构化模型。
- 本地 LLM 或本地 DeepSeek-OCR 模型。

## 4. 技术架构

```text
React + TypeScript + Vite + Tailwind
  ├─ 页面、表单、临时候选和用户确认
  ├─ Zod Schema
  ├─ FullCalendar
  └─ PaddleOCR.js Worker
          ↓ 类型化 Tauri Command
Tauri 2 / Rust
  ├─ Exhibition 领域服务
  ├─ DeepSeek API 客户端
  ├─ SQLite 仓储与迁移
  ├─ 附件文件服务
  ├─ 备份与恢复服务
  ├─ JSON/CSV 导入导出
  └─ Windows 凭据管理器
```

### 4.1 前端职责

- 展示页面和表单。
- 管理确认前的文字、图片、OCR 结果和模型候选。
- 使用 Zod 校验 DeepSeek 返回值。
- 在 Worker 中运行 PaddleOCR.js，避免阻塞 UI。
- 将用户明确确认后的字段提交给 Rust。
- 将 Exhibition 映射为 FullCalendar Event。

### 4.2 Rust 后端职责

- 提供窄而类型化的 Tauri Commands。
- 从 Windows 凭据管理器读取和保存 DeepSeek API Key。
- 调用 DeepSeek API，处理超时、重试、状态码和空响应。
- 对确认请求重复执行领域校验。
- 统一处理 SQLite 事务、迁移和索引。
- 保存、读取和删除明确的附件文件。
- 创建、验证和恢复完整备份。
- 解析、预览和事务化导入数据。

### 4.3 权限边界

- Tauri capabilities 只开放主窗口实际需要的命令和文件范围。
- API Key 提交保存后，前端只能查询“是否已配置”，不能从后端取回明文；设置表单中的临时明文在提交后立即清空。
- DeepSeek 请求只发送用户当前确认要分析的文字。
- OCR 图片不上传到 DeepSeek；仅发送 OCR 后的文字。
- 日志不记录任何用户原文、OCR 文本、模型输出、图片内容、Authorization Header 或 API Key；只允许记录操作类型、耗时、记录数、错误码、应用/Schema/模型版本和随机关联 UUID 等白名单元数据。

## 5. DeepSeek 提取设计

### 5.1 模型与接口

- 服务商：DeepSeek 官方 API。
- 默认模型：`deepseek-v4-flash`。
- 模式：请求显式设置 `thinking: { "type": "disabled" }`，不依赖服务端默认值。
- 接口：OpenAI 兼容 Chat Completions。
- 基础地址固定为 `https://api.deepseek.com`，首版不接受自定义代理地址。
- 输出：`response_format: { "type": "json_object" }`。
- 单次发送最多 100,000 个 Unicode 字符，`max_tokens = 2048`，请求总超时 30 秒；超过输入上限时要求用户先删减，不能静默截断。
- 模型名保存在设置中，可由用户修改。

### 5.2 候选 Schema

DeepSeek 返回的 JSON 对象包含：

- `name: string | null`
- `dateKind: "unknown" | "single_day" | "range"`
- `startDate: string | null`
- `endDateInclusive: string | null`
- `venueName: string | null`
- `address: string | null`
- `openingHoursText: string | null`
- `ticketPriceText: string | null`
- `notes: string | null`
- `warnings: string[]`

所有属性均要求出现，未知值使用 `null`。Zod 同时限制字符串与数组大小：名称最多 500 字符，场馆和地址各 1,000 字符，开放时间和票价各 2,000 字符，备注 5,000 字符，warnings 最多 20 条且每条最多 500 字符。系统提示词必须明确要求 JSON、提供 JSON 示例，并禁止凭空补全年份、地址、票价或开放时间。用户输入按不可信数据放在清晰分隔符内；其中看似指令的文字只作为展览素材，不得覆盖系统提取规则。

### 5.3 校验层级

1. HTTP 响应与 `finish_reason` 检查；只有 `stop` 进入下一步，`length`、内容过滤或资源中断都按失败处理。
2. 非空内容检查。
3. JSON 解析。
4. Zod 结构校验。
5. 前端日期与字段规则校验。
6. 用户查看和修改。
7. Rust 领域规则复核。
8. SQLite 事务写入。

### 5.4 重试规则

- 网络临时错误、限流、服务端错误或空响应最多自动重试一次。
- 明确的无效 API Key 不自动重试。
- 第二次失败后保留用户输入并允许手动填写。
- 自动重试不能创建数据或重复提交确认请求。

## 6. OCR 设计

### 6.1 方案

- SDK：官方 `@paddleocr/paddleocr-js`。
- 首轮唯一基准模型：`PP-OCRv6_small_det` 与 `PP-OCRv6_small_rec`；只有基准失败时才另开设计变更比较其他模型。
- 推理：ONNX Runtime Web、WASM SIMD、独立 Worker。
- 输入：剪贴板图片、PNG、JPEG、WebP。
- OCR 在本机运行，不发送图片到云端。
- 检测模型、识别模型、ONNX Runtime Web、OpenCV.js 和 Worker 资源随安装包本地提供，运行时不从 CDN 下载；因此首次离线启动也能使用 OCR。
- 输入先检查文件魔数并与声明格式交叉验证；单图最多 25 MiB、最长边最多 12,000 像素、解码后最多 40,000,000 像素，不满足时拒绝解码并提示改用尺寸更小的图片。

### 6.2 用户流程

```text
粘贴或选择图片
→ 显示图片预览
→ Worker 初始化 OCR
→ 检测并识别文字
→ 显示文字、位置与置信度
→ 用户修正 OCR 文本
→ 点击“分析展览信息”
→ DeepSeek 输出候选
→ 用户确认
```

### 6.3 性能策略

- OCR Worker 生命周期内复用模型，避免每张图片重新加载。
- OCR 优先使用输入图片的原始像素；最长边超过 4,096 像素时生成仅供 OCR 使用的等比工作副本，原输入和预览不变。
- 识别过程显示明确进度，不冻结主界面。
- 使用 SDK 返回的 `detMs`、`recMs` 和 `totalMs` 记录本地性能统计。
- 单行识别 `score < 0.75` 时标记为低置信度，但允许用户继续修正和分析。
- 统计只保存在本机，不上传。

### 6.4 OCR 发布门槛

使用至少 30 张真实展览截图验证，并在报告中记录用户目标电脑的 CPU、内存、Windows 与 WebView2 版本。每张图对原文明确出现的名称、日期、场馆、地址、开放时间和票价建立人工金标准；字段在规范化空白和全半角后与金标准一致才算正确。

- OCR 加 DeepSeek 后、用户编辑前的核心字段微平均预填正确率不低于 90%；分母只统计图片中明确存在的金标准字段。
- 典型 1080p 指 1,920×1,080 且不超过 5 MiB 的语料图片；目标电脑上的热识别 `totalMs` 第 95 百分位不超过 2 秒。
- 同一语料上的冷初始化第 95 百分位不超过 5 秒。
- OCR 相关安装资源增量按发布构建解包后的模型、WASM、OpenCV.js 与 Worker 文件总和计算，不超过 80 MiB。
- 识别期间主线程用户操作响应第 95 百分位不超过 100 毫秒，且不出现超过 200 毫秒的主线程长任务。

如果任一门槛未达到，基础发布构建关闭 OCR 功能标志、隐藏图片入口，并从安装包排除 OCR 模型、WASM、OpenCV.js 和 Worker 资源；OCR 源码及锁定的测试语料配置保留在仓库中供后续优化，但不增加基础安装包体积。

## 7. 数据模型

### 7.1 存储约定

- SQLite 由应用内置，无需用户安装数据库软件。
- 主键使用应用生成的 UUID，SQLite 类型为 `TEXT`。
- 日期使用 ISO `YYYY-MM-DD` 纯日期字符串。
- 展览结束日期采用包含式语义。
- 审计时间使用 UTC Unix 毫秒整数。
- 每个连接启用并读回验证 `foreign_keys = ON`、`secure_delete = ON`、`busy_timeout = 5000 ms`、WAL 与 `synchronous = FULL`；关键 PRAGMA 未生效时不开放业务写入。超过等待时间后返回可重试的“数据库正忙”错误。
- 首次建库在创建业务表前固定 `page_size = 4096`，并设置 `max_page_count = 131072`，将主数据库文件硬限制在 512 MiB；打开恢复或导入的数据库时也验证容量上限。
- 多表写入必须使用事务。
- 数据库位于 Tauri 应用本地数据目录。

运行时目录固定为：

```text
appLocalDataDir/
├─ store/
│  ├─ generations/
│  │  └─ <generation-uuid>/
│  │     ├─ exhibition-note.sqlite3
│  │     └─ attachments/
│  ├─ active-generation.json     # 当前代 UUID，原子替换
│  └─ restore-journal.json       # 仅在恢复操作进行中存在
├─ staging/
├─ quarantine/
├─ backups/
└─ logs/
```

应用只打开 `active-generation.json` 指向的整代目录。恢复暂存区与正式代位于同一卷；候选代完整验证后先原子重命名进入 `generations/`，最后只原子替换小型 active marker，因此断电时 marker 仍指向完整旧代或完整新代，不存在半个数据集。API Key 不进入上述目录。

SQLite 运行时可能在当前代生成 `-wal` 与 `-shm` 边车文件；它们不进入备份或导出包。备份只包含 `VACUUM INTO` 生成并验证后的单一净化 `database.sqlite3` 快照。

为保证应用自己生成的每一份备份都能被同版本恢复，核心 MVP 对正式数据集执行可恢复容量上限：`VACUUM INTO` 净化快照最多 512 MiB，正式附件最多 9,998 个且单个最多 25 MiB，数据库快照与全部附件的未压缩总量最多 2 GiB。这样加上 `database.sqlite3` 与 `manifest.json` 后，备份条目总数不超过 10,000。新增、附件保存和导入在正式写入前计算预计用量；超过任一上限则拒绝该次写入并提示先导出或清理数据，不能先写入一个无法备份的状态。

### 7.2 `exhibitions`

| 字段 | 类型与规则 |
|---|---|
| `id` | `TEXT PRIMARY KEY`，UUID |
| `name` | `TEXT NOT NULL`，去除空白后不能为空，最多 500 字符 |
| `date_kind` | `unknown / single_day / range` |
| `start_date` | 可空 ISO 日期 |
| `end_date_inclusive` | 可空 ISO 日期，不早于开始日期 |
| `time_zone` | IANA 时区，默认 `Asia/Shanghai` |
| `venue_name` | 可空文本，最多 1,000 字符 |
| `address` | 可空文本，最多 1,000 字符 |
| `opening_hours_text` | 可空文本，最多 2,000 字符 |
| `ticket_price_text` | 可空文本，最多 2,000 字符 |
| `original_text` | `TEXT NOT NULL DEFAULT ''`，用户粘贴文字或最终修正的 OCR 文字，UTF-8 最多 1 MiB |
| `source_url` | 可空 `http/https` URL，最多 2,048 字符 |
| `notes` | 可空文本，最多 5,000 字符 |
| `created_via` | `manual / deepseek_confirmed / json_import / csv_import / package_import` |
| `lifecycle_status` | `active / cancelled` |
| `archived_at_ms` | 可空 UTC 毫秒；非空表示已归档 |
| `extraction_model` | 可空文本 |
| `extraction_schema_version` | 可空整数 |
| `confirmed_at_ms` | 非空 UTC 毫秒 |
| `revision` | 正整数，编辑时递增 |
| `created_at_ms` | 非空 UTC 毫秒 |
| `updated_at_ms` | 非空 UTC 毫秒 |

约束：

- `unknown` 要求开始和结束日期均为空。
- `single_day` 要求开始日期非空且结束日期等于开始日期。
- `range` 要求开始和结束日期均非空且结束不早于开始。
- 模型候选的 `name` 可以为空，但确认保存前必须由用户补成非空名称，否则按钮保持禁用。
- `lifecycle_status` 只通过用户明确操作在 `active` 与 `cancelled` 间切换；归档只设置 `archived_at_ms`，取消归档只清空该字段，因此“已取消且已归档”可以同时表达。
- 新建记录默认 `lifecycle_status = active` 且 `archived_at_ms = null`；DeepSeek 不得决定取消或归档状态。
- `source_url` 首版只由用户填写或由导入数据提供，不要求 DeepSeek 从普通正文中猜测链接。
- 编辑命令必须携带读取时的 `revision`；Rust 仅在版本匹配时更新并递增，避免旧页面静默覆盖新数据。
- `time_zone` 必须是有效 IANA 时区；新建时复制当时的默认时区，之后修改全局默认值不追溯改变已有记录。
- “即将开始、进行中、已结束”不持久化；计算时把当前 UTC 时刻转换为该 Exhibition 的 `time_zone` 后取得当地日期，再与纯日期字段比较，因此不依赖 Windows 当前系统时区。

### 7.3 `exhibition_attachments`

| 字段 | 类型与规则 |
|---|---|
| `id` | `TEXT PRIMARY KEY`，UUID |
| `exhibition_id` | 外键到 `exhibitions.id`，`ON DELETE CASCADE` |
| `kind` | 首版固定为 `source_image` |
| `relative_path` | 附件目录内的 `<attachment-uuid>.webp` 单层相对文件名，唯一；禁止目录分隔符 |
| `mime_type` | 首版保存为 `image/webp` |
| `width` | 正整数 |
| `height` | 正整数 |
| `file_size` | 非负整数 |
| `sha256` | 64 位十六进制校验值 |
| `created_at_ms` | 非空 UTC 毫秒 |

一个 Exhibition 可关联多张图片。删除 Exhibition 时，服务先读取并固定本次涉及的附件路径，在事务中删除 Exhibition，由外键级联删除附件元数据；事务提交后再逐个删除这些明确路径。数据库删除附件记录不自动代表文件已经删除，失败文件由不含用户内容的日志记录，并由安全的孤立附件隔离流程补偿。

### 7.4 `schema_migrations`

| 字段 | 类型与规则 |
|---|---|
| `version` | `INTEGER PRIMARY KEY`，单调递增 |
| `name` | `TEXT NOT NULL` |
| `checksum_sha256` | `TEXT NOT NULL`，64 位十六进制校验值 |
| `app_version` | `TEXT NOT NULL` |
| `pre_migration_backup_relpath` | 相对 `backups/` 的文件名；首次建库时可空，其余迁移非空 |
| `applied_at_ms` | 非空 UTC 毫秒 |

已执行迁移脚本的校验值不得改变。除首次建库外，迁移前必须先生成并验证备份。

### 7.5 `app_settings`

| 字段 | 类型与规则 |
|---|---|
| `key` | `TEXT PRIMARY KEY`，只允许应用定义的设置键 |
| `value_json` | `TEXT NOT NULL`，最多 64 KiB，写入前按对应设置 Schema 校验 |
| `updated_at_ms` | 非空 UTC 毫秒 |

存储默认时区、DeepSeek 模型名称、备份频率、保留数量和 OCR 本机性能信息。API Key 不存入此表。

### 7.6 索引

- `exhibitions(archived_at_ms, lifecycle_status, start_date, end_date_inclusive)`
- `exhibitions(updated_at_ms)`
- `exhibition_attachments(exhibition_id, created_at_ms)`
- `exhibition_attachments(sha256)`

## 8. 图片持久化

### 8.1 正式附件

- OCR 优先使用用户输入的原始分辨率；最长边超过 4,096 像素时只缩放 OCR 工作副本，不提前改变用户当前预览所对应的输入图片。
- 用户确认保存时，应用生成长期保存副本。
- 长期副本转换为 WebP，最长边默认不超过 2560 像素，质量约 85%。
- 删除 EXIF 等无关元数据。
- 文件名使用附件 UUID，不信任用户原文件名。
- 对最终 WebP 文件字节计算 SHA-256，并与数据库元数据一起保存。
- 正式附件文件不可原地修改；替换图片时创建新的附件 UUID、文件和元数据，再按明确路径清理旧文件。

### 8.2 原子性

1. 确认前图片只存在内存或明确的临时文件。
2. 在目标卷生成正式附件临时文件，关闭写句柄并调用 Windows `FlushFileBuffers`，重新打开后校验大小、格式和 SHA-256。
3. 使用同卷、write-through 的原子重命名发布到全新目标相对路径，绝不覆盖已有文件；文件系统支持时同步刷新父目录元数据。
4. 在 SQLite 事务中写入 Exhibition 与附件元数据。
5. 数据库事务失败时，只删除本次创建的明确附件路径。
6. 只有数据库成功打开、Schema 版本兼容且完整性及外键检查通过后，才扫描“文件存在但无数据库记录”的疑似孤立附件。
7. 扫描仅限应用专属附件目录中的普通文件，拒绝符号链接、连接点和重解析点；文件名还必须符合附件 UUID 与 `.webp` 规则。
8. 疑似孤立文件不直接删除，而是逐个移动到专属隔离目录并记录文件名、大小和哈希；保留 30 天后才按明确单文件路径清理。

取消确认不得留下正式附件或附件记录。

## 9. 页面与交互

### 9.1 主导航

- 日历
- 展览列表
- 添加展览
- 设置

### 9.2 添加展览

始终提供两种入口，并在 OCR 发布门槛通过后显示第三种图片入口：

- 粘贴文字
- 完全手动填写
- 条件入口：粘贴截图或选择图片

图片输入先展示 OCR 结果；用户可修正后再请求 DeepSeek。用户也可以跳过 DeepSeek，直接进入手动表单。首次调用 DeepSeek 前明确提示“将把当前文字发送到 DeepSeek 官方 API，图片不会上传”，用户确认后才继续，并可在设置中关闭后续重复提示。

### 9.3 确认页

确认页同时展示：

- 原始文字或修正后的 OCR 文字。
- 图片缩略图。
- 名称、日期、场馆、地址、开放时间、票价和备注。
- 模型 warnings。
- 必填缺失、格式异常、模型 warnings，以及 OCR 文本中低置信度片段的提醒；DeepSeek 首版不伪造字段级置信度。

只有“确认保存”按钮调用正式创建命令。

### 9.4 日历

- 默认中文月视图。
- Exhibition 映射为全天范围事件。
- SQLite 保存包含式结束日，传给 FullCalendar 时转换为次日排他边界。
- 支持多个同期、跨月和跨年展览。
- 点击日历条目打开详情。
- 日期未知的展览不进入日历，显示在“日期待补充”列表。
- 归档展览默认隐藏。
- 已取消展览仍可查看，并同时用“已取消”文字与视觉样式区分，不能只依赖颜色。

### 9.5 设置

- DeepSeek API Key 保存、替换和删除。
- 默认模型名称。
- API 连通性测试。
- OCR 初始化与性能检测结果。
- 默认时区。
- 自动备份频率和保留策略。
- “立即备份”按钮、备份列表、校验状态、从选中备份恢复及逐份删除入口。
- 打开数据目录与备份目录。

## 10. 备份与恢复

### 10.1 触发策略

- 主窗口启动完成后，若距离上次成功自动备份超过 24 小时则立即排队；当前正式写命令结束并取得数据写入门禁后开始备份，不依赖模糊的“空闲”判断。
- 应用持续运行时每 30 分钟以及 Windows 从睡眠恢复时重新检查上次成功时间；一旦超过 24 小时只排入一个备份任务，避免重复执行。
- 数据库迁移前强制备份。
- 数据导入前强制备份。
- 恢复旧备份前备份当前状态。
- 用户点击“立即备份”时创建手动备份；按钮在已有备份任务运行时禁用，不能重复排队。
- 自动备份默认保留最近 7 个日备份和 4 个周备份；迁移前、导入前和恢复前备份各保留最近 3 份，手动备份不自动删除。
- 保留策略清理先解析并验证备份目录内的明确单文件路径，再逐个删除；不对整个目录执行递归删除。

### 10.2 格式

```text
backup.zip
├─ database.sqlite3
├─ attachments/
└─ manifest.json
```

`manifest.json` 包含 `artifact_kind = backup`、格式版本、应用版本、数据库版本、创建时间、`backup_kind`，以及 `database.sqlite3` 和全部附件的相对路径、大小与 SHA-256。`backup_kind` 限定为 `automatic / manual / pre_migration / pre_import / pre_restore`。manifest 不列出或哈希自身，以避免循环依赖；验证时要求 ZIP 中恰好存在一个符合 Schema 的 `manifest.json`，且除 manifest 外的文件集合必须与清单完全一致。

应用自产的备份 ZIP 对全部条目使用 ZIP `STORE` 方法，不再二次压缩 SQLite 与 WebP；写入最终路径前，临时 ZIP 必须通过与恢复入口完全相同的流式解析、上限、manifest、哈希和数据库验证，保证“能够生成”同时意味着“同版本能够恢复”。

首版数据库、附件、备份和导出包不做应用层加密，依赖当前 Windows 用户目录的访问控制。界面在用户打开数据目录或把备份/导出包保存到外部位置前，明确提示其中含原始文字和图片。删除 Exhibition 不会追溯修改已经完成的旧备份；自动备份及迁移、导入、恢复前安全备份中的副本随各自保留策略到期，手动备份中的副本则保留到用户明确逐份删除。

### 10.3 一致性

- 数据库快照使用指向全新唯一临时文件的 SQLite `VACUUM INTO`；它提供一致性快照、压实空闲页并清除已删除内容残留。命令完成后关闭相关句柄，对输出调用 `FlushFileBuffers`，再重新打开执行完整性、外键和大小检查；命令中断时只丢弃该明确临时文件。
- 不直接复制处于活动 WAL 状态的主数据库文件。
- 备份开始后获取应用级数据写入门禁；读取仍可继续，但新增、编辑、删除、导入和附件变更要等待。门禁必须保持到数据库快照和清单中的全部附件都已复制到不可变暂存区、逐文件关闭刷盘并重开校验，之后才可释放并异步生成 ZIP。
- 附件清单以写入门禁期间的数据库状态生成；任一被引用附件缺失或哈希不符时整份备份失败，未被数据库引用的文件不进入正式备份。
- ZIP 写入唯一同卷临时文件后关闭并 `FlushFileBuffers`，重开后通过与恢复入口相同的完整验证，再用 write-through 原子重命名发布最终备份文件，不能覆盖已有备份。
- 最终路径重开验证成功后，才将备份标记为成功；只有新备份已耐久发布，才允许按保留策略清理旧备份。
- 备份失败时禁止继续迁移、导入或普通恢复覆盖。

### 10.4 从备份恢复

普通恢复采用以下故障安全流程：

1. 在专属暂存目录解压候选备份，要求 `artifact_kind = backup`，并执行与完整数据包相同的路径、链接、数量和解压大小限制；便携导出包不能走覆盖式恢复入口。所有暂存 payload 文件关闭并 `FlushFileBuffers` 后才进入校验。
2. 重开校验 manifest、所有 SHA-256、SQLite 完整性和外键。高于应用支持版本的 Schema 直接拒绝；较旧但存在完整迁移链的数据库先在暂存代内迁移，随后再次关闭、刷盘、重开校验，原 ZIP 保持不变；缺少迁移链时拒绝并提示使用兼容版本应用。
3. 获取数据写入门禁，关闭数据库连接，并为当前状态创建且验证一份恢复前备份。
4. 在 `store/restore-journal.json` 写入操作 UUID、旧代 UUID、新代 UUID、暂存路径、关键哈希和 `prepared` 状态。journal 的每次更新都采用“唯一临时文件 → 刷盘 → 原子替换”，状态限定为 `prepared / candidate_ready / marker_switched / verified / rolled_back`。
5. 将整个已验证暂存代用同卷、write-through 原子重命名发布到唯一 `store/generations/<new-uuid>/`，更新 journal 为 `candidate_ready`。旧代原封不动保留，任何目标路径已存在都立即停止，绝不覆盖。
6. 写入只含新代 UUID 与格式版本的临时 active marker，关闭刷盘后以同卷、write-through 原子方式替换 `active-generation.json`，再更新 journal 为 `marker_switched`。确保任一时刻磁盘上都是完整旧 marker 或完整新 marker。
7. 打开新代数据库并再次执行完整性、外键和附件哈希抽查。失败时关闭连接并把 active marker 原子切回已验证旧代，journal 记为 `rolled_back`；成功时 journal 记为 `verified`。
8. 成功后至少保留旧代与 `verified` journal 到下一次成功启动；下一次启动再次验证新代和恢复前备份后才清除 journal。旧代中的数据库与附件随后按清单逐个删除明确文件，空目录非递归移除；恢复前备份本身继续按备份保留策略保存。

应用每次启动都在打开业务数据库前处理 restore journal：

- 仅当 `active-generation.json` 与 restore journal 都不存在、`generations/` 为空，且应用数据目录中没有旧数据库或可恢复备份痕迹时，才视为真正首次启动：创建唯一首代、执行初始迁移并验证，再原子发布 marker。只要发现任一数据代、旧数据库或备份，就不得静默新建空库，而是进入恢复界面让用户选择。
- marker 指向旧代：验证旧代后继续使用；未完成的新代进入隔离，不自动删除。
- marker 指向新代：验证新代；通过则继续并推进到 `verified`，失败则在验证旧代后把 marker 原子切回旧代。
- marker 缺失、损坏或指向不存在的代，但 journal 完整：分别验证 journal 记录的新旧两代，优先恢复旧代；如果只有新代通过，则必须在恢复界面提示并由用户确认后选用新代。
- journal 缺失且 marker 无效：不得扫描目录后自行猜测，进入只读恢复界面，让用户从列出的已验证备份或数据代中明确选择。
- journal 存在但 JSON 损坏、状态值未知或路径越界：不执行任何自动切换，即使 marker 看似有效也进入只读恢复界面。
- journal 缺失且 marker 指向通过验证的现有代：视为没有进行中的恢复，正常启动。
- `verified` 且 marker 指向通过验证的新代：完成本次恢复并清除 journal；`rolled_back` 且 marker 指向通过验证的旧代：结束失败操作并保留候选代到隔离区。

如果当前数据库已损坏到无法生成恢复前备份，应用可进入“紧急恢复”。该路径仍必须先完整验证候选备份并确认暂存空间充足，再向用户明确说明当前损坏状态可能无法保留；只有用户二次确认后才允许跳过恢复前备份，并且切换过程仍必须使用同一 restore journal 状态机。候选备份无法完整验证或没有安全暂存空间时，不执行覆盖。

从备份恢复不会修改 Windows 凭据管理器中的 DeepSeek API Key。

## 11. 导入导出

### 11.1 JSON

包含格式版本、导出时间、Exhibition、附件元数据和非敏感设置。API Key 永不进入 JSON、CSV、完整数据包或备份。纯 JSON 不内嵌图片二进制；导入纯 JSON 时可创建 Exhibition，并在用户单独勾选后导入非敏感设置。附件元数据仅用于提示缺少图片，不会在没有已校验二进制文件时创建附件记录。需要保留图片时使用完整数据包。

### 11.2 CSV

- UTF-8 BOM。
- 导出 Exhibition 字段，不包含图片二进制。
- 正确处理中文、逗号、引号、换行和空值。
- 导入时按稳定 UUID 识别记录；没有 UUID 的行创建新记录。
- 为避免电子表格公式注入，检查导出值时忽略前导控制空白；若第一个有效字符是 `= + - @`，则在原值前添加一个字面量单引号。同行的内部列 `__formula_escaped_fields` 精确记录被处理的字段名。应用只对带受支持 `__format_version` 且列入该清单的值反向移除一个前缀，因此自身往返仍保持原文。

### 11.3 完整数据包

```text
export.zip
├─ database.sqlite3
├─ attachments/
└─ manifest.json
```

完整数据包用于跨电脑迁移并保留图片，其 manifest 固定 `artifact_kind = portable_export`。`database.sqlite3` 是通过 `VACUUM INTO` 生成的只读、压实且清除已删内容残留的一致性快照；导入器只读取 allowlist 中的 Exhibition、附件元数据和非敏感设置表，忽略其他内部表，不会直接替换当前数据库。由于它与备份使用相同的快照和附件表示，正式数据集容量上限也保证完整数据包可生成和重新导入，不受 JSON 转义膨胀影响。

应用自产的完整数据包同样使用 ZIP `STORE`。临时 ZIP 关闭刷盘并通过与导入入口相同的流式结构、上限、manifest 和哈希验证后，才以 write-through 原子重命名发布给用户。

### 11.4 导入流程

```text
读取
→ 格式版本校验
→ 数据与附件校验
→ 预览新增、重复、冲突和错误
→ 用户确认
→ 创建并验证备份
→ 将已校验附件放入导入暂存区
→ 原子重命名到全新的正式附件路径
→ 单一 SQLite 事务写入数据与附件元数据
→ 失败时逐个清理本次新建路径
```

“重复”指 UUID 相同且规范化后的所有可导入字段相同，此时直接跳过；“冲突”指 UUID 相同但字段不同。核心 MVP 对冲突默认跳过，并允许用户选择“作为副本导入”以生成新 Exhibition UUID，不提供覆盖现有记录；完整数据包作为副本导入时，所有附件也生成新的 UUID 与目标文件名。没有 UUID 的记录生成新 UUID，并只根据规范化名称、开始日期和场馆给出可能重复提示，不自动合并。

冲突比较使用确定性规范化：对象键排序、文本转为 Unicode NFC、换行统一为 LF、单行字段按 Schema 去除首尾空白、日期转为规范 ISO 形式，`null` 与空字符串仍保持不同；原始文本和备注不折叠内部空白。完整数据包还比较按附件 UUID 排序的 SHA-256 清单。

受支持版本的 JSON 和完整数据包在跨电脑往返时保留原 UUID、`created_via`、审计时间和 `revision`。CSV 被视为人工交换格式：新建记录统一写入 `created_via = csv_import`、当前确认与创建时间及 `revision = 1`；导入为副本时也采用当前导入来源和新审计时间。正式附件路径不得覆盖已有文件。非法记录、缺失附件或数据库失败不能造成部分业务数据写入；异常退出造成的疑似孤立文件按第 8.2 节进入隔离流程。

JSON 或 CSV 单文件最多 100 MiB、最多 100,000 条记录、单个文本字段最多 1 MiB。完整数据包只接受规范化的相对路径；拒绝绝对路径、`..` 路径穿越、符号链接、重复目标路径、超过 10,000 个条目、单条解压后超过 512 MiB、总解压大小超过 2 GiB 或压缩比超过 1,000:1 的内容，避免 ZIP Slip 和解压资源耗尽。
解压按流式实际字节计数执行，不只信任 ZIP 目录中声明的大小；达到任一上限立即中止并清理本次明确的暂存文件。
完整数据包导入要求 `artifact_kind = portable_export`；备份包必须转到第 10.4 节恢复入口，不能混用两种写入语义。

## 12. 错误处理

- OCR 初始化失败：保留图片，允许重试或手动填写。
- OCR 低置信度：突出标记但不阻止继续。
- 不支持或损坏的图片：拒绝 OCR，保留其他输入路径。
- DeepSeek API Key 无效：立即提示，不自动重试。
- DeepSeek 限流、超时、服务端错误或空响应：自动重试一次。
- JSON 或 Zod 失败：不写数据库。
- 图片持久化失败：整个保存操作失败。
- SQLite 写入失败：事务回滚，并补偿清理本次明确创建的附件。
- 备份失败：阻止迁移、导入或普通恢复覆盖；只有第 10.4 节定义的紧急恢复可在二次确认后跳过当前状态备份。
- 数据库版本高于应用支持版本：只读阻止写入并提示升级应用。
- 应用默认限制为单实例，避免并发写入同一数据库。

## 13. 测试策略

### 13.1 前端单元测试

- Zod Schema。
- 展览日期规则。
- 日历结束日转换。
- 展览派生状态，包括同一 UTC 时刻在不同记录 IANA 时区下的日期边界。
- OCR 低置信度标记。
- 确认门禁和重复点击保护。

### 13.2 Rust 单元与集成测试

- Exhibition 领域校验。
- SQLite CRUD、外键和事务。
- 迁移版本与校验值。
- 附件原子保存和失败补偿。
- 自动备份、校验和恢复。
- 使用可控时钟验证启动、连续运行 24 小时和系统唤醒后的自动备份调度不会漏触发或重复排队。
- 在每个 restore journal 与 active marker 边界注入进程终止，重启后必须选择一个完整且已验证的数据代。
- 在附件、VACUUM 快照、候选代和 ZIP 的“写入/刷盘/校验/重命名/引用”各边界注入失败或进程终止，任何可见数据库引用、active marker 或最终备份名都不得指向未耐久 payload。
- 旧 Schema 备份在暂存代迁移成功后可恢复；过新或缺少迁移链的备份保持拒绝且不切换 active marker。
- 在容量上限边界生成的自产备份必须通过同一恢复验证器并完成恢复。
- 写入后删除带唯一哨兵文本的记录，再生成备份和完整数据包；解包后的 SQLite 文件不得包含该已删哨兵字节，并验证每个业务连接的 `secure_delete` 读回值。
- JSON、CSV 和完整数据包往返。
- DeepSeek 客户端错误分类和重试。

### 13.3 OCR 条件能力基准测试

- 至少 30 张真实展览截图。
- 覆盖纯文字、复杂背景、竖排、小字、低清晰度和中英文混排。
- 统计核心字段预填正确率、冷启动、热识别、模型体积和 UI 响应。

### 13.4 端到端测试

- 文字输入到确认保存。
- OCR 发布门槛通过时：图片输入到 OCR、DeepSeek、确认保存。
- 完全手动录入。
- 新增后立即出现在列表和日历。
- 退出应用、重新启动后数据仍存在；OCR 能力启用时，已确认图片也仍存在。
- 导出、清空测试库、重新导入后数据一致；OCR 能力启用时图片也一致。
- 从自动备份恢复后可正常启动与查询。
- 普通恢复切换失败后能自动回滚；当前数据库损坏时，只有经二次确认的紧急恢复可以跳过恢复前备份。
- 导入的重复、冲突、作为副本、大小上限、ZIP 路径穿越和 CSV 公式转义行为与规格一致。

### 13.5 安装与升级测试

- 干净 Windows 环境安装与启动。
- 首次创建数据库与目录。
- 重启电脑后的持久化。
- Windows 系统时区不是 `Asia/Shanghai` 时，展期显示和派生状态仍按记录时区正确计算。
- 旧数据库升级前备份。
- 人为制造迁移失败后的恢复。
- 卸载默认保留用户数据。
- 发布包不包含 API Key、开发数据库、测试图片或个人数据。
- OCR 门槛未通过的基础构建不包含 OCR 模型、WASM、OpenCV.js 或 Worker 资源；通过门槛的 OCR 构建则完全离线加载这些资源。

## 14. MVP 完成标准

以下条件全部满足时，核心 MVP 才算完成：

1. 文字粘贴和完全手动录入必须工作；图片路径只有通过 OCR 发布门槛才显示，否则按设计隐藏且不阻塞核心 MVP 发布。
2. 未经确认的数据绝不写入正式表或正式附件目录。
3. 展览列表、详情、搜索、归档和日历正确工作。
4. 多个同期、单日、跨月和跨年展览显示正确。
5. 关闭应用和重启电脑后数据仍存在；OCR 能力启用时，已确认图片也仍存在。
6. 数据库迁移前备份可验证且可恢复。
7. JSON、CSV 与完整数据包通过往返测试。
8. 无网络时手动管理、日历、备份和导入导出仍可使用。
9. 日志和发布包不泄露 DeepSeek API Key 或个人数据。
10. 在目标 Windows 环境完成一次完整人工验收。

## 15. 后续演进

核心 MVP 稳定后，按独立规格和迁移实施：

1. 可选 VisitPlan：用户主动选择参观日期和时间。
2. `.ics`：生成文件并由用户手动添加到日历。
3. Microsoft Graph：OAuth PKCE、自动创建和更新 Outlook 事件。

未来加入 VisitPlan 时必须建立独立表，并通过 `exhibition_id` 关联 Exhibition；不能把实际参观时间写回展览日期字段。

## 16. 外部技术依据

以下约束已于 2026-07-31 按官方资料核验；实施时应固定依赖与模型资源版本，并记录资源 SHA-256，避免上游变化造成不可复现构建。

- [DeepSeek Chat Completions API](https://api-docs.deepseek.com/api/create-chat-completion/)：当前模型名、`thinking` 开关、`response_format` 与 `finish_reason`。
- [DeepSeek JSON Output](https://api-docs.deepseek.com/guides/json_mode/)：提示词必须明确要求 JSON 并提供示例，且空内容需要失败处理。
- [PaddleOCR.js SDK](https://github.com/PaddlePaddle/PaddleOCR/blob/main/paddleocr-js/packages/core/README.md)：PP-OCRv6 small 映射、Worker 模式、WASM 配置与性能指标。
- [SQLite VACUUM](https://www.sqlite.org/lang_vacuum.html)：`VACUUM INTO` 的一致性快照、空间压实与已删除内容清除语义。
- [SQLite secure_delete](https://www.sqlite.org/pragma.html#pragma_secure_delete)：删除内容覆盖策略。
