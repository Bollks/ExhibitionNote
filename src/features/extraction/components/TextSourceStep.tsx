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
    <section className="text-source-step">
      <h1>添加展览</h1>
      <label htmlFor="exhibition-source-text">粘贴展览介绍文字</label>
      <textarea
        id="exhibition-source-text"
        placeholder="在此粘贴展览名称、日期、地点、开放时间、票价等介绍文字"
        rows={10}
        value={text}
        onChange={(event) => onTextChange(event.target.value)}
      />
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
