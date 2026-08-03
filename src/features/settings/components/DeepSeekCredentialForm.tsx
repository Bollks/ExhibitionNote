import { useEffect, useRef, useState } from "react";
import {
  clearDeepSeekApiKey,
  getDeepSeekCredentialStatus,
  setDeepSeekApiKey,
} from "../api/credentials";
import { DeepSeekConnectionTest } from "./DeepSeekConnectionTest";

export function DeepSeekCredentialForm() {
  const [configured, setConfigured] = useState<boolean>();
  const [apiKey, setApiKey] = useState("");
  const [message, setMessage] = useState<string>();
  const saving = useRef(false);

  useEffect(() => {
    void getDeepSeekCredentialStatus()
      .then((status) => setConfigured(status.configured))
      .catch(() => setMessage("无法读取 API Key 状态。"));
  }, []);

  return (
    <section className="settings-card" aria-labelledby="deepseek-key-heading">
      <h2 id="deepseek-key-heading">DeepSeek API Key</h2>
      <p>
        状态：
        {configured === undefined
          ? "正在读取…"
          : configured
            ? "已配置"
            : "未配置"}
      </p>
      <form
        onSubmit={(event) => {
          event.preventDefault();
          if (saving.current || !apiKey.trim()) return;
          saving.current = true;
          void setDeepSeekApiKey(apiKey)
            .then((status) => {
              setConfigured(status.configured);
              setApiKey("");
              setMessage("API Key 已安全保存。");
            })
            .catch(() => setMessage("API Key 保存失败。"))
            .finally(() => {
              saving.current = false;
            });
        }}
      >
        <label>
          API Key
          <input
            autoComplete="off"
            type="password"
            value={apiKey}
            onChange={(event) => setApiKey(event.target.value)}
          />
        </label>
        <div className="action-row">
          <button type="submit">保存 API Key</button>
          <button
            type="button"
            disabled={!configured}
            onClick={() => {
              if (!window.confirm("确认清除已保存的 DeepSeek API Key？"))
                return;
              void clearDeepSeekApiKey()
                .then((status) => {
                  setConfigured(status.configured);
                  setMessage("API Key 已清除。");
                })
                .catch(() => setMessage("API Key 清除失败。"));
            }}
          >
            清除 API Key
          </button>
        </div>
      </form>
      <DeepSeekConnectionTest configured={configured === true} />
      {message ? <p role="status">{message}</p> : null}
    </section>
  );
}
