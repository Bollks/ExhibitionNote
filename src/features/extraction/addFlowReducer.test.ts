import { expect, it } from "vitest";
import { addFlowReducer, initialAddFlowState } from "./addFlowReducer";

const candidate = {
  name: null,
  dateKind: "unknown" as const,
  startDate: null,
  endDateInclusive: null,
  venueName: null,
  address: null,
  openingHoursText: null,
  ticketPriceText: null,
  notes: null,
  warnings: [],
};
const receipt = {
  requestId: crypto.randomUUID(),
  receiptId: crypto.randomUUID(),
  model: "deepseek-v4-flash",
  systemFingerprint: null,
  attemptCount: 1 as const,
  schemaVersion: 1 as const,
};

it("allows only the explicit analyze-review-confirm-save path", () => {
  const editing = addFlowReducer(initialAddFlowState, {
    type: "EDIT_TEXT",
    text: "原文",
  });
  const analyzing = addFlowReducer(editing, { type: "ANALYZE" });
  const reviewing = addFlowReducer(analyzing, {
    type: "ANALYSIS_SUCCEEDED",
    candidate,
    receipt,
  });
  expect(
    addFlowReducer(reviewing, { type: "SAVE_SUCCEEDED", exhibitionId: "x" }),
  ).toBe(reviewing);
  const saving = addFlowReducer(reviewing, { type: "CONFIRM_SAVE" });
  expect(
    addFlowReducer(saving, { type: "SAVE_SUCCEEDED", exhibitionId: "x" }),
  ).toEqual({
    phase: "saved",
    exhibitionId: "x",
  });
});

it("retains source text after analysis failure and discards candidates on back", () => {
  const analyzing = addFlowReducer(
    {
      phase: "editing_source",
      text: "保留的原文",
      error: null,
    },
    { type: "ANALYZE" },
  );
  const failed = addFlowReducer(analyzing, {
    type: "ANALYSIS_FAILED",
    error: {
      code: "deepseek_network_error",
      message: "连接失败",
      retryable: true,
      requestId: crypto.randomUUID(),
    },
  });
  expect(failed).toMatchObject({ phase: "editing_source", text: "保留的原文" });
  const reviewing = addFlowReducer(analyzing, {
    type: "ANALYSIS_SUCCEEDED",
    candidate,
    receipt,
  });
  expect(addFlowReducer(reviewing, { type: "BACK_TO_SOURCE" })).toEqual({
    phase: "editing_source",
    text: "保留的原文",
    error: null,
  });
});
