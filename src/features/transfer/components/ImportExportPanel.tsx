import { useState } from "react";
import type {
  ConflictAction,
  ImportKind,
  ImportSession,
} from "../../../shared/contracts/transfer";
import {
  cancelImport,
  commitImport,
  exportCsv,
  exportJson,
  previewImport,
} from "../api/transfer";

export function ImportExportPanel() {
  const [preview, setPreview] = useState<ImportSession>();
  const [conflictAction, setConflictAction] = useState<ConflictAction>("skip");
  const [busy, setBusy] = useState(false);
  const [message, setMessage] = useState<string>();

  async function runExport(action: () => Promise<unknown>) {
    setBusy(true);
    try {
      const result = await action();
      setMessage(result ? "导出完成。" : "已取消导出。");
    } catch {
      setMessage("导出失败，请重新选择一个不存在的文件名。");
    } finally {
      setBusy(false);
    }
  }

  async function openPreview(kind: ImportKind) {
    setBusy(true);
    try {
      const result = await previewImport(kind);
      if (result) setPreview(result);
    } catch {
      setMessage("导入文件无效或超出大小限制。");
    } finally {
      setBusy(false);
    }
  }

  async function closePreview() {
    if (preview) await cancelImport(preview.sessionId).catch(() => undefined);
    setPreview(undefined);
  }

  return (
    <section className="transfer-panel">
      <h2>导入与导出</h2>
      <p>
        JSON 适合完整保留字段；CSV 可用 Excel 打开。两种格式都不包含 DeepSeek
        API Key，图片需要使用备份文件保留。
      </p>
      <div className="action-row">
        <button
          disabled={busy}
          onClick={() => void runExport(exportJson)}
          type="button"
        >
          导出 JSON
        </button>
        <button
          disabled={busy}
          onClick={() => void runExport(exportCsv)}
          type="button"
        >
          导出 CSV
        </button>
        <button
          disabled={busy}
          onClick={() => void openPreview("json")}
          type="button"
        >
          导入 JSON
        </button>
        <button
          disabled={busy}
          onClick={() => void openPreview("csv")}
          type="button"
        >
          导入 CSV
        </button>
      </div>
      {message ? <p role="status">{message}</p> : null}
      {preview ? (
        <div aria-label="导入预览" className="import-preview" role="dialog">
          <h3>确认导入：{preview.fileName}</h3>
          <p>
            共 {preview.totalCount} 条；新增 {preview.newCount} 条；重复{" "}
            {preview.duplicateCount} 条；冲突 {preview.conflictCount} 条。
          </p>
          {preview.conflictCount ? (
            <label>
              冲突记录
              <select
                onChange={(event) =>
                  setConflictAction(event.target.value as ConflictAction)
                }
                value={conflictAction}
              >
                <option value="skip">跳过（推荐）</option>
                <option value="importAsCopy">作为副本导入</option>
              </select>
            </label>
          ) : null}
          <ul>
            {preview.rows.slice(0, 100).map((row) => (
              <li key={row.id}>
                {row.name} ·{" "}
                {row.disposition === "new"
                  ? "新增"
                  : row.disposition === "duplicate"
                    ? "重复"
                    : "冲突"}
              </li>
            ))}
          </ul>
          <div className="action-row">
            <button
              disabled={busy}
              onClick={() =>
                void (async () => {
                  setBusy(true);
                  try {
                    const result = await commitImport(
                      preview.sessionId,
                      conflictAction,
                    );
                    setPreview(undefined);
                    setMessage(
                      `导入完成：新增 ${result.importedCount} 条，跳过 ${result.skippedCount} 条。`,
                    );
                  } catch {
                    setMessage("导入失败，当前数据没有部分写入。");
                  } finally {
                    setBusy(false);
                  }
                })()
              }
              type="button"
            >
              确认导入
            </button>
            <button
              className="secondary-button"
              disabled={busy}
              onClick={() => void closePreview()}
              type="button"
            >
              取消
            </button>
          </div>
        </div>
      ) : null}
    </section>
  );
}
