# Windows 个人版发布检查表

本安装包仅供个人本机使用，未进行代码签名。Windows 可能显示“未知发布者”提示。

自动检查：

- 基础构建不包含 OCR 模型、PaddleOCR、OpenCV、ONNX Runtime 或 OCR Worker。
- 安装包清单不包含 `.env`、用户数据库、备份、测试夹具、语料或 source map。
- 安装包使用 NSIS 当前用户安装模式；构建工具缓存在本次构建的 D 盘目标目录。
- WebView2 使用内嵌引导程序；若电脑缺少兼容运行时，安装阶段可能需要联网。
- 卸载程序不应删除 `%LOCALAPPDATA%` 中的 ExhibitionNote 个人数据。

最终人工验收时记录：Windows 版本、WebView2 版本、应用版本、安装包 SHA-256、安装/重启/卸载/重装结果。

## 当前自动构建证据

- 构建时间：2026-08-07（Asia/Shanghai）
- 应用版本：0.1.0
- 变体：base（OCR 未进入安装包）
- 安装包：`ExhibitionNote_0.1.0_x64-setup.exe`
- 大小：5,176,924 字节
- SHA-256：`6ee8c1ba1d5176fe1e4063e20abd55050abf5e78a0163a8e99b865dd27116f75`
- 发布清单审计：通过
- 安装、重启、卸载、重装：等待最终集中人工验收
