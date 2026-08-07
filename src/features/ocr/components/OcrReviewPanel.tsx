import type { OcrResult } from "../runtime/contracts";

interface Props {
  result: OcrResult | null;
  text: string;
  onTextChange: (text: string) => void;
}

export function OcrReviewPanel({ result, text, onTextChange }: Props) {
  return (
    <div className="ocr-review-panel">
      {result?.lines.some((line) => line.lowConfidence) ? (
        <p className="warning">检测到低置信度文字，请重点核对后再分析。</p>
      ) : null}
      {result ? (
        <ul className="ocr-lines" aria-label="OCR 识别行">
          {result.lines.map((line, index) => (
            <li
              className={line.lowConfidence ? "ocr-line-low" : undefined}
              key={index}
            >
              <span>{line.text}</span>
              {line.lowConfidence ? <small>低置信度</small> : null}
            </li>
          ))}
        </ul>
      ) : null}
      <label htmlFor="ocr-corrected-text">OCR 文字</label>
      <textarea
        id="ocr-corrected-text"
        placeholder="识别结果会显示在这里，也可以直接手动输入"
        rows={8}
        value={text}
        onChange={(event) => onTextChange(event.target.value)}
      />
    </div>
  );
}
