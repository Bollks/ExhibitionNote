import type { ConfirmedExhibitionInput } from "../../../shared/contracts/exhibition";
import { createConfirmedExhibition } from "../../exhibitions/api/exhibitions";
import { ExhibitionFieldsForm } from "../../exhibitions/components/ExhibitionFieldsForm";
import type { ExtractionReceipt } from "../addFlowReducer";
import {
  candidateToConfirmedDefaults,
  type ExhibitionCandidate,
} from "../model/candidate";

interface Props {
  text: string;
  candidate: ExhibitionCandidate;
  receipt: ExtractionReceipt;
  timeZone: string;
  onBack: () => void;
  onSaving: () => void;
  onSaveFailed: () => void;
  onSaved: (exhibitionId: string) => void;
  sourceImageDraftIds?: string[];
}

export function ExhibitionReviewStep({
  text,
  candidate,
  receipt,
  timeZone,
  onBack,
  onSaving,
  onSaveFailed,
  onSaved,
  sourceImageDraftIds = [],
}: Props) {
  return (
    <section>
      <div className="page-heading">
        <p className="eyebrow">DeepSeek 候选 · {receipt.model}</p>
        <h1>确认展览信息</h1>
        <p>请检查并修改所有字段。点击确认前不会保存正式记录。</p>
      </div>
      {candidate.warnings.length ? (
        <div className="warning">
          <strong>需要注意：</strong>
          <ul>
            {candidate.warnings.map((warning) => (
              <li key={warning}>{warning}</li>
            ))}
          </ul>
        </div>
      ) : null}
      <ExhibitionFieldsForm
        defaultValues={candidateToConfirmedDefaults(candidate, text, timeZone)}
        onSubmit={async (exhibition: ConfirmedExhibitionInput) => {
          onSaving();
          try {
            const created = await createConfirmedExhibition({
              exhibition,
              provenance: { kind: "deepseek", receiptId: receipt.receiptId },
              sourceImageDraftIds,
            });
            onSaved(created.id);
          } catch (error) {
            onSaveFailed();
            throw error;
          }
        }}
      />
      <button className="secondary-button" onClick={onBack} type="button">
        返回原文
      </button>
    </section>
  );
}
