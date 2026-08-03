import { beforeEach, expect, it, vi } from "vitest";
import { analyzeExhibitionText } from "./deepseek";

const { invoke } = vi.hoisted(() => ({ invoke: vi.fn() }));
vi.mock("@tauri-apps/api/core", () => ({ invoke }));

beforeEach(() => vi.clearAllMocks());

const envelope = {
  requestId: "018f89f0-8904-7cc5-b824-2f540120f25f",
  receiptId: "018f89f0-8904-7cc5-b824-2f540120f260",
  model: "deepseek-v4-flash",
  systemFingerprint: null,
  attemptCount: 1,
  schemaVersion: 1,
};

it("strictly validates the untrusted candidate after parsing the envelope", async () => {
  invoke.mockResolvedValue({
    ...envelope,
    candidate: {
      name: null,
      dateKind: "unknown",
      startDate: null,
      endDateInclusive: null,
      venueName: null,
      address: null,
      openingHoursText: null,
      ticketPriceText: null,
      notes: null,
      warnings: [],
    },
  });
  const result = await analyzeExhibitionText("原文");
  expect(result.candidate.name).toBeNull();
  expect(invoke).toHaveBeenCalledWith("analyze_exhibition_text", {
    request: { text: "原文" },
  });
});

it("rejects extra model fields locally and never saves an Exhibition", async () => {
  invoke.mockResolvedValue({
    ...envelope,
    candidate: { unexpected: true },
  });
  await expect(analyzeExhibitionText("原文")).rejects.toMatchObject({
    code: "invalid_model_output",
  });
  expect(invoke).toHaveBeenCalledTimes(1);
});
