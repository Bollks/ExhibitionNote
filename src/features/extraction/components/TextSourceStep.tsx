import { DeepSeekDataNotice } from "./DeepSeekDataNotice";

interface Props {
  text: string;
  analyzing: boolean;
  error: string | null;
  onTextChange: (text: string) => void;
  onAnalyze: () => void;
  onManual: () => void;
}

export function TextSourceStep({
  text,
  analyzing,
  error,
  onTextChange,
  onAnalyze,
  onManual,
}: Props) {
  return (
    <section>
      <h1>添加展览</h1>
      <label>
        粘贴展览介绍文字
        <textarea
          rows={10}
          value={text}
          onChange={(event) => onTextChange(event.target.value)}
        />
      </label>
      <DeepSeekDataNotice />
      {error ? <p role="alert">{error}</p> : null}
      <div className="action-row">
        <button
          disabled={analyzing || !text.trim()}
          onClick={onAnalyze}
          type="button"
        >
          {analyzing ? "正在分析…" : "使用 DeepSeek 分析"}
        </button>
        <button disabled={analyzing} onClick={onManual} type="button">
          完全手动填写
        </button>
      </div>
    </section>
  );
}
