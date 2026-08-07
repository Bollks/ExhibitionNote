import { useEffect, useState } from "react";
import type { BackupSummary } from "../../../shared/contracts/backup";
import {
  createManualBackup,
  deleteBackup,
  listBackups,
  openBackupDirectory,
  openDataDirectory,
  verifyBackup,
} from "../api/backups";
import { restoreBackup } from "../api/restore";

const kindLabel: Record<BackupSummary["kind"], string> = {
  automatic: "自动备份",
  manual: "手动备份",
  pre_migration: "升级前安全备份",
  pre_import: "导入前安全备份",
  pre_restore: "恢复前安全备份",
};

export function BackupRestorePanel() {
  const [items, setItems] = useState<BackupSummary[]>([]);
  const [busy, setBusy] = useState(false);
  const [message, setMessage] = useState<string>();
  async function refresh() {
    setItems(await listBackups());
  }
  useEffect(() => {
    let active = true;
    void listBackups()
      .then((backups) => {
        if (active) setItems(backups);
      })
      .catch(() => {
        if (active) setMessage("备份列表读取失败。");
      });
    return () => {
      active = false;
    };
  }, []);
  async function run(action: () => Promise<unknown>, success: string) {
    if (busy) return;
    setBusy(true);
    setMessage(undefined);
    try {
      await action();
      await refresh();
      setMessage(success);
    } catch {
      setMessage("操作失败，请稍后重试。");
    } finally {
      setBusy(false);
    }
  }
  function directoryWarning(action: () => Promise<void>) {
    if (
      window.confirm(
        "此目录可能包含展览原文和图片，请谨慎复制或分享。是否继续打开？",
      )
    )
      void action();
  }
  return (
    <section className="backup-panel">
      <h2>本地备份</h2>
      <p>
        应用每 24
        小时检查一次是否需要自动备份。备份包含数据库、展览原文和已保存的原始图片。
      </p>
      <div className="action-row">
        <button
          disabled={busy}
          onClick={() =>
            void run(createManualBackup, "手动备份已创建并通过校验。")
          }
          type="button"
        >
          {busy ? "正在处理…" : "立即备份"}
        </button>
        <button
          className="secondary-button"
          onClick={() => directoryWarning(openBackupDirectory)}
          type="button"
        >
          打开备份目录
        </button>
        <button
          className="secondary-button"
          onClick={() => directoryWarning(openDataDirectory)}
          type="button"
        >
          打开数据目录
        </button>
      </div>
      {message ? <p role="status">{message}</p> : null}
      {items.length ? (
        <ul className="backup-list">
          {items.map((item) => (
            <li key={item.fileName}>
              <div>
                <strong>{kindLabel[item.kind]}</strong>
                <p>{new Date(item.createdAtMs).toLocaleString()}</p>
                <p>
                  {(item.byteCount / 1024 / 1024).toFixed(1)} MiB ·{" "}
                  {item.verified ? "已校验" : "未校验"}
                </p>
              </div>
              <div className="action-row">
                <button
                  disabled={busy}
                  onClick={() =>
                    void run(
                      () => verifyBackup(item.fileName),
                      "备份校验通过。",
                    )
                  }
                  type="button"
                >
                  校验
                </button>
                <button
                  className="danger-button"
                  disabled={busy}
                  onClick={() => {
                    if (window.confirm("确认永久删除这一份备份？"))
                      void run(
                        () => deleteBackup(item.fileName),
                        "备份已删除。",
                      );
                  }}
                  type="button"
                >
                  删除
                </button>
                <button
                  disabled={busy}
                  onClick={() => {
                    const first = window.confirm(
                      "恢复会先为当前数据创建安全备份，然后用所选备份替换当前展览数据。是否继续？",
                    );
                    if (
                      first &&
                      window.confirm(
                        "请再次确认：恢复完成后必须关闭并重新打开应用。",
                      )
                    ) {
                      void run(
                        () => restoreBackup(item.fileName),
                        "恢复完成。请立即关闭并重新打开应用。",
                      );
                    }
                  }}
                  type="button"
                >
                  恢复
                </button>
              </div>
            </li>
          ))}
        </ul>
      ) : (
        <p>还没有可用备份。</p>
      )}
    </section>
  );
}
