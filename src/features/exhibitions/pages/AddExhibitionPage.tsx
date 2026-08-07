import { useEffect, useReducer, useRef, useState } from "react";
import { useNavigate } from "react-router";
import type { CommandError } from "../../../shared/contracts/command";
import {
  addFlowReducer,
  initialAddFlowState,
  type ExtractionReceipt,
} from "../../extraction/addFlowReducer";
import { analyzeExhibitionText } from "../../extraction/api/deepseek";
import { DEEPSEEK_DATA_NOTICE } from "../../extraction/components/DeepSeekDataNotice";
import { ExhibitionReviewStep } from "../../extraction/components/ExhibitionReviewStep";
import { TextSourceStep } from "../../extraction/components/TextSourceStep";
import { getAppSettings, updateAppSettings } from "../../settings/api/settings";
import type { AppSettings } from "../../../shared/contracts/settings";
import { ocrRuntime } from "../../../config/features";
import { ImageInputPanel } from "../../ocr/components/ImageInputPanel";
import { discardSourceImageDraft } from "../../ocr/api/imageDrafts";
import { createConfirmedExhibition } from "../api/exhibitions";
import { ExhibitionFieldsForm } from "../components/ExhibitionFieldsForm";
import { emptyExhibitionInput } from "../model/defaultExhibition";

function commandError(error: unknown): CommandError {
  if (
    typeof error === "object" &&
    error &&
    "code" in error &&
    "message" in error &&
    "retryable" in error &&
    "requestId" in error
  ) {
    return error as CommandError;
  }
  return {
    code: "unexpected_command_error",
    message: "分析失败，请稍后重试。",
    retryable: false,
    requestId: crypto.randomUUID(),
  };
}

export function AddExhibitionPage() {
  const navigate = useNavigate();
  const submitting = useRef(false);
  const analyzing = useRef(false);
  const [settings, setSettings] = useState<AppSettings>();
  const [manual, setManual] = useState(false);
  const [flow, dispatch] = useReducer(addFlowReducer, initialAddFlowState);
  const [error, setError] = useState<string>();
  const [sourceImageDraftIds, setSourceImageDraftIds] = useState<string[]>([]);
  const sourceImageDraftIdsRef = useRef<string[]>([]);
  const savedRef = useRef(false);

  useEffect(() => {
    sourceImageDraftIdsRef.current = sourceImageDraftIds;
  }, [sourceImageDraftIds]);

  useEffect(
    () => () => {
      if (!savedRef.current) {
        for (const draftId of sourceImageDraftIdsRef.current) {
          void discardSourceImageDraft(draftId);
        }
      }
    },
    [],
  );

  useEffect(() => {
    void getAppSettings()
      .then(setSettings)
      .catch(() => setError("无法读取默认设置。"));
  }, []);

  if (error) return <p role="alert">{error}</p>;
  if (!settings) return <p role="status">正在准备表单…</p>;

  if (manual) {
    return (
      <section className="content-panel">
        <div className="page-heading">
          <p className="eyebrow">手动录入</p>
          <h1>添加展览</h1>
          <p>填写后需要点击“确认保存”，此前不会写入正式数据。</p>
        </div>
        <ExhibitionFieldsForm
          defaultValues={emptyExhibitionInput(settings.defaultTimeZone)}
          onSubmit={async (exhibition) => {
            if (submitting.current) return;
            submitting.current = true;
            try {
              const created = await createConfirmedExhibition({
                exhibition,
                provenance: { kind: "manual" },
                sourceImageDraftIds,
              });
              savedRef.current = true;
              navigate(`/exhibitions/${created.id}`);
            } catch (caught) {
              submitting.current = false;
              throw caught;
            }
          }}
        />
      </section>
    );
  }

  if (flow.phase === "reviewing" || flow.phase === "saving") {
    return (
      <section className="content-panel">
        <ExhibitionReviewStep
          candidate={flow.candidate}
          receipt={flow.receipt}
          text={flow.text}
          timeZone={settings.defaultTimeZone}
          sourceImageDraftIds={sourceImageDraftIds}
          onBack={() => dispatch({ type: "BACK_TO_SOURCE" })}
          onSaving={() => dispatch({ type: "CONFIRM_SAVE" })}
          onSaveFailed={() => dispatch({ type: "SAVE_FAILED" })}
          onSaved={(exhibitionId) => {
            savedRef.current = true;
            dispatch({ type: "SAVE_SUCCEEDED", exhibitionId });
            navigate(`/exhibitions/${exhibitionId}`);
          }}
        />
      </section>
    );
  }

  const sourceText = flow.phase === "saved" ? "" : flow.text;
  const sourceError =
    flow.phase === "editing_source" ? (flow.error?.message ?? null) : null;
  return (
    <section className="content-panel">
      {ocrRuntime.enabled ? (
        <ImageInputPanel
          runtime={ocrRuntime}
          text={sourceText}
          onTextChange={(text) => dispatch({ type: "EDIT_TEXT", text })}
          onDraftStaged={(draftId) =>
            setSourceImageDraftIds((current) =>
              current.includes(draftId) ? current : [...current, draftId],
            )
          }
          onDraftRemoved={(draftId) =>
            setSourceImageDraftIds((current) =>
              current.filter((value) => value !== draftId),
            )
          }
        />
      ) : null}
      <TextSourceStep
        analyzing={flow.phase === "analyzing"}
        error={sourceError}
        text={sourceText}
        onManual={() => setManual(true)}
        onTextChange={(text) => dispatch({ type: "EDIT_TEXT", text })}
        onAnalyze={() => {
          if (analyzing.current || flow.phase !== "editing_source") return;
          void (async () => {
            if (!settings.deepseekNoticeAcknowledged) {
              if (!window.confirm(DEEPSEEK_DATA_NOTICE)) return;
              const saved = await updateAppSettings({
                ...settings,
                deepseekNoticeAcknowledged: true,
              });
              setSettings(saved);
            }
            analyzing.current = true;
            dispatch({ type: "ANALYZE" });
            try {
              const { candidate, ...receipt } = await analyzeExhibitionText(
                flow.text,
              );
              dispatch({
                type: "ANALYSIS_SUCCEEDED",
                candidate,
                receipt: receipt satisfies ExtractionReceipt,
              });
            } catch (caught) {
              dispatch({
                type: "ANALYSIS_FAILED",
                error: commandError(caught),
              });
            } finally {
              analyzing.current = false;
            }
          })();
        }}
      />
    </section>
  );
}
