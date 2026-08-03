import { render, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { MemoryRouter } from "react-router";
import { beforeEach, expect, it, vi } from "vitest";
import { AddExhibitionPage } from "./AddExhibitionPage";

const {
  createConfirmedExhibition,
  getAppSettings,
  updateAppSettings,
  analyzeExhibitionText,
} = vi.hoisted(() => ({
  createConfirmedExhibition: vi.fn(),
  getAppSettings: vi.fn(),
  updateAppSettings: vi.fn(),
  analyzeExhibitionText: vi.fn(),
}));
vi.mock("../api/exhibitions", () => ({ createConfirmedExhibition }));
vi.mock("../../settings/api/settings", () => ({
  getAppSettings,
  updateAppSettings,
}));
vi.mock("../../extraction/api/deepseek", () => ({ analyzeExhibitionText }));

const settings = {
  defaultTimeZone: "Asia/Shanghai",
  deepseekModel: "deepseek-v4-flash",
  backupPolicy: {
    automaticIntervalHours: 24,
    dailyRetention: 7,
    weeklyRetention: 4,
    safetyRetention: 3,
  },
  deepseekNoticeAcknowledged: true,
  ocrBenchmarkResult: null,
};

beforeEach(() => {
  createConfirmedExhibition
    .mockReset()
    .mockResolvedValue({ id: "018f89f0-8904-7cc5-b824-2f540120f25f" });
  getAppSettings.mockReset().mockResolvedValue(settings);
  updateAppSettings.mockReset().mockResolvedValue(settings);
  analyzeExhibitionText.mockReset().mockResolvedValue({
    requestId: "018f89f0-8904-7cc5-b824-2f540120f250",
    receiptId: "018f89f0-8904-7cc5-b824-2f540120f251",
    model: "deepseek-v4-flash",
    systemFingerprint: null,
    attemptCount: 1,
    schemaVersion: 1,
    candidate: {
      name: "模型候选展览",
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
});

it("does not write before confirmation and ignores a fast double click", async () => {
  const user = userEvent.setup();
  render(
    <MemoryRouter>
      <AddExhibitionPage />
    </MemoryRouter>,
  );
  await screen.findByRole("button", { name: "完全手动填写" });
  expect(
    screen.getByPlaceholderText(/在此粘贴展览名称、日期、地点/),
  ).toBeVisible();
  await user.click(screen.getByRole("button", { name: "完全手动填写" }));
  await user.type(screen.getByLabelText("展览名称"), "手动录入展览");
  expect(createConfirmedExhibition).not.toHaveBeenCalled();
  await user.dblClick(screen.getByRole("button", { name: "确认保存" }));
  await waitFor(() =>
    expect(createConfirmedExhibition).toHaveBeenCalledTimes(1),
  );
  expect(createConfirmedExhibition).toHaveBeenCalledWith(
    expect.objectContaining({
      provenance: { kind: "manual" },
      sourceImageDraftIds: [],
    }),
  );
});

it("analysis only creates a record after the review confirmation", async () => {
  const user = userEvent.setup();
  render(
    <MemoryRouter>
      <AddExhibitionPage />
    </MemoryRouter>,
  );
  await user.type(await screen.findByLabelText("粘贴展览介绍文字"), "展览原文");
  await user.click(screen.getByRole("button", { name: "使用 DeepSeek 分析" }));
  expect(
    await screen.findByRole("heading", { name: "确认展览信息" }),
  ).toBeInTheDocument();
  expect(createConfirmedExhibition).not.toHaveBeenCalled();
  await user.click(screen.getByRole("button", { name: "确认保存" }));
  await waitFor(() =>
    expect(createConfirmedExhibition).toHaveBeenCalledTimes(1),
  );
  expect(createConfirmedExhibition).toHaveBeenCalledWith(
    expect.objectContaining({
      provenance: {
        kind: "deepseek",
        receiptId: "018f89f0-8904-7cc5-b824-2f540120f251",
      },
      sourceImageDraftIds: [],
    }),
  );
});
