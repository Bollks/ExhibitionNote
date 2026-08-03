import type { CommandError } from "../../shared/contracts/command";
import type { ExhibitionCandidate } from "./model/candidate";

export type ExtractionReceipt = {
  requestId: string;
  receiptId: string;
  model: string;
  systemFingerprint: string | null;
  attemptCount: 1 | 2;
  schemaVersion: 1;
};

export type AddFlowState =
  | { phase: "editing_source"; text: string; error: CommandError | null }
  | { phase: "analyzing"; text: string }
  | {
      phase: "reviewing";
      text: string;
      candidate: ExhibitionCandidate;
      receipt: ExtractionReceipt;
    }
  | {
      phase: "saving";
      text: string;
      candidate: ExhibitionCandidate;
      receipt: ExtractionReceipt;
    }
  | { phase: "saved"; exhibitionId: string };

export type AddFlowAction =
  | { type: "EDIT_TEXT"; text: string }
  | { type: "ANALYZE" }
  | { type: "ANALYSIS_FAILED"; error: CommandError }
  | {
      type: "ANALYSIS_SUCCEEDED";
      candidate: ExhibitionCandidate;
      receipt: ExtractionReceipt;
    }
  | { type: "BACK_TO_SOURCE" }
  | { type: "CONFIRM_SAVE" }
  | { type: "SAVE_FAILED" }
  | { type: "SAVE_SUCCEEDED"; exhibitionId: string };

export const initialAddFlowState: AddFlowState = {
  phase: "editing_source",
  text: "",
  error: null,
};

export function addFlowReducer(
  state: AddFlowState,
  action: AddFlowAction,
): AddFlowState {
  switch (action.type) {
    case "EDIT_TEXT":
      return state.phase === "editing_source"
        ? { ...state, text: action.text, error: null }
        : state;
    case "ANALYZE":
      return state.phase === "editing_source" && state.text.trim()
        ? { phase: "analyzing", text: state.text }
        : state;
    case "ANALYSIS_FAILED":
      return state.phase === "analyzing"
        ? { phase: "editing_source", text: state.text, error: action.error }
        : state;
    case "ANALYSIS_SUCCEEDED":
      return state.phase === "analyzing"
        ? {
            phase: "reviewing",
            text: state.text,
            candidate: action.candidate,
            receipt: action.receipt,
          }
        : state;
    case "BACK_TO_SOURCE":
      return state.phase === "reviewing" || state.phase === "saving"
        ? { phase: "editing_source", text: state.text, error: null }
        : state;
    case "CONFIRM_SAVE":
      return state.phase === "reviewing"
        ? { ...state, phase: "saving" }
        : state;
    case "SAVE_FAILED":
      return state.phase === "saving"
        ? { ...state, phase: "reviewing" }
        : state;
    case "SAVE_SUCCEEDED":
      return state.phase === "saving"
        ? { phase: "saved", exhibitionId: action.exhibitionId }
        : state;
  }
}
