import { useEffect, useRef, useState } from "react";
import type {
  OcrClient,
  OcrProgressPhase,
  OcrResult,
  OcrRuntimeAvailability,
} from "../runtime/contracts";
import { isSupportedImageMime } from "../model/inputValidation";
import { OcrReviewPanel } from "./OcrReviewPanel";
import { discardSourceImageDraft, stageSourceImage } from "../api/imageDrafts";

type EnabledRuntime = Extract<OcrRuntimeAvailability, { enabled: true }>;

type ImageItem = {
  id: string;
  file: File;
  previewUrl: string;
  phase: OcrProgressPhase | null;
  result: OcrResult | null;
  error: string | null;
  draftId: string | null;
};

const phaseLabels: Record<OcrProgressPhase, string> = {
  validating: "校验图片",
  preprocessing: "处理图片",
  initializing: "初始化本地识别",
  recognizing: "识别文字",
};

interface Props {
  runtime: EnabledRuntime;
  text: string;
  onTextChange: (text: string) => void;
  onDraftStaged?: (draftId: string) => void;
  onDraftRemoved?: (draftId: string) => void;
}

export function ImageInputPanel({
  runtime,
  text,
  onTextChange,
  onDraftStaged = () => undefined,
  onDraftRemoved = () => undefined,
}: Props) {
  const [items, setItems] = useState<ImageItem[]>([]);
  const [latestResult, setLatestResult] = useState<OcrResult | null>(null);
  const client = useRef<Promise<OcrClient> | null>(null);
  const textRef = useRef(text);
  const activeRef = useRef(true);
  const removedIds = useRef(new Set<string>());

  useEffect(() => {
    textRef.current = text;
  }, [text]);

  useEffect(
    () => {
      activeRef.current = true;
      return () => {
        activeRef.current = false;
        for (const item of items)
          if (item.previewUrl) URL.revokeObjectURL(item.previewUrl);
        if (client.current)
          void client.current.then((value) => value.dispose());
      };
    },
    // Image URLs are individually revoked on removal; this captures the final list on unmount.
    // eslint-disable-next-line react-hooks/exhaustive-deps
    [],
  );

  async function recognize(item: ImageItem): Promise<void> {
    if (!isSupportedImageMime(item.file.type)) {
      update(item.id, {
        error: "仅支持 PNG、JPEG 或 WebP 图片。",
        phase: null,
      });
      return;
    }
    client.current ??= runtime.createClient();
    try {
      const result = await (
        await client.current
      ).recognize(item.file, item.id, ({ phase }) =>
        update(item.id, { phase, error: null }),
      );
      update(item.id, { phase: null, result, error: null });
      setLatestResult(result);
      const combined = [textRef.current.trim(), result.text.trim()]
        .filter(Boolean)
        .join("\n");
      textRef.current = combined;
      onTextChange(combined);
    } catch {
      update(item.id, {
        phase: null,
        error: "本地文字识别失败，可重试或直接手动输入。",
      });
    }
  }

  function update(id: string, patch: Partial<ImageItem>): void {
    setItems((current) =>
      current.map((item) => (item.id === id ? { ...item, ...patch } : item)),
    );
  }

  async function stageAndRecognize(item: ImageItem): Promise<void> {
    try {
      const draft = await stageSourceImage(item.file);
      if (!activeRef.current || removedIds.current.has(item.id)) {
        await discardSourceImageDraft(draft.draftId).catch(() => undefined);
        return;
      }
      update(item.id, { draftId: draft.draftId, error: null });
      onDraftStaged(draft.draftId);
      await recognize({ ...item, draftId: draft.draftId });
    } catch {
      update(item.id, {
        phase: null,
        error: "图片暂存失败，请检查格式和大小后重试。",
      });
    }
  }

  function addFiles(files: File[]): void {
    for (const file of files) {
      const item: ImageItem = {
        id: crypto.randomUUID(),
        file,
        previewUrl:
          typeof URL.createObjectURL === "function"
            ? URL.createObjectURL(file)
            : "",
        phase: null,
        result: null,
        error: null,
        draftId: null,
      };
      setItems((current) => [...current, item]);
      void stageAndRecognize(item);
    }
  }

  return (
    <section
      className="image-input-panel"
      onPaste={(event) => {
        const files = Array.from(event.clipboardData.items)
          .map((item) => (item.kind === "file" ? item.getAsFile() : null))
          .filter((file): file is File => file !== null);
        if (files.length) {
          event.preventDefault();
          addFiles(files);
        }
      }}
    >
      <h2>从图片识别文字</h2>
      <p>图片只在本机处理；发送给 DeepSeek 的只有你确认或修正后的文字。</p>
      <label className="secondary-button" htmlFor="ocr-image-files">
        选择图片
      </label>
      <input
        accept="image/png,image/jpeg,image/webp"
        id="ocr-image-files"
        multiple
        type="file"
        onChange={(event) => addFiles(Array.from(event.target.files ?? []))}
      />
      {items.length ? (
        <ul className="ocr-image-list">
          {items.map((item) => (
            <li key={item.id}>
              {item.previewUrl ? (
                <img alt={item.file.name} src={item.previewUrl} />
              ) : null}
              <div>
                <strong>{item.file.name}</strong>
                {item.phase ? (
                  <p role="status">{phaseLabels[item.phase]}…</p>
                ) : null}
                {item.error ? <p role="alert">{item.error}</p> : null}
                <div className="action-row">
                  {item.error ? (
                    <button
                      onClick={() =>
                        void (item.draftId
                          ? recognize(item)
                          : stageAndRecognize(item))
                      }
                      type="button"
                    >
                      重试识别
                    </button>
                  ) : null}
                  <button
                    onClick={() => {
                      removedIds.current.add(item.id);
                      if (item.previewUrl) URL.revokeObjectURL(item.previewUrl);
                      if (item.draftId) {
                        void discardSourceImageDraft(item.draftId);
                        onDraftRemoved(item.draftId);
                      }
                      setItems((current) =>
                        current.filter(({ id }) => id !== item.id),
                      );
                    }}
                    type="button"
                  >
                    移除图片
                  </button>
                </div>
              </div>
            </li>
          ))}
        </ul>
      ) : null}
      <OcrReviewPanel
        result={latestResult}
        text={text}
        onTextChange={(value) => {
          textRef.current = value;
          onTextChange(value);
        }}
      />
    </section>
  );
}
