import { useRef, useState } from "react";
import { testDeepSeekConnection } from "../../extraction/api/deepseek";

interface Props {
  configured: boolean;
}

export function DeepSeekConnectionTest({ configured }: Props) {
  const running = useRef(false);
  const [message, setMessage] = useState<string>();

  if (!configured) return <p>请先保存 API Key</p>;
  return (
    <div>
      <button
        type="button"
        onClick={() => {
          if (running.current) return;
          running.current = true;
          setMessage("正在测试…");
          void testDeepSeekConnection()
            .then((status) =>
              setMessage(
                status.available
                  ? `${status.model}：连接成功`
                  : `${status.model}：当前模型不可用`,
              ),
            )
            .catch((error: unknown) => {
              const code =
                typeof error === "object" && error && "code" in error
                  ? error.code
                  : null;
              setMessage(
                code === "deepseek_api_key_invalid"
                  ? "API Key 无效"
                  : "连接失败，请重试",
              );
            })
            .finally(() => {
              window.setTimeout(() => {
                running.current = false;
              }, 0);
            });
        }}
      >
        测试 DeepSeek 连接
      </button>
      {message ? <p role="status">{message}</p> : null}
    </div>
  );
}
