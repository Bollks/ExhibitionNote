import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { MemoryRouter, Route, Routes } from "react-router";
import { beforeEach, expect, it, vi } from "vitest";
import { ExhibitionDetailPage } from "./ExhibitionDetailPage";

const {
  getExhibition,
  setExhibitionLifecycle,
  setExhibitionArchived,
  deleteExhibition,
} = vi.hoisted(() => ({
  getExhibition: vi.fn(),
  setExhibitionLifecycle: vi.fn(),
  setExhibitionArchived: vi.fn(),
  deleteExhibition: vi.fn(),
}));
vi.mock("../api/exhibitions", () => ({
  getExhibition,
  setExhibitionLifecycle,
  setExhibitionArchived,
  deleteExhibition,
}));

beforeEach(() => {
  getExhibition.mockReset().mockResolvedValue({
    id: "018f89f0-8904-7cc5-b824-2f540120f25f",
    name: "详情展览",
    dateKind: "unknown",
    startDate: null,
    endDateInclusive: null,
    timeZone: "Asia/Shanghai",
    venueName: null,
    address: null,
    openingHoursText: null,
    ticketPriceText: null,
    originalText: "",
    sourceUrl: null,
    notes: null,
    createdVia: "manual",
    lifecycleStatus: "active",
    archivedAtMs: null,
    extractionModel: null,
    extractionSchemaVersion: null,
    confirmedAtMs: 1,
    revision: 1,
    createdAtMs: 1,
    updatedAtMs: 1,
  });
  setExhibitionLifecycle
    .mockReset()
    .mockRejectedValue({ code: "revision_conflict" });
  vi.spyOn(window, "confirm").mockReturnValue(true);
});

it("shows the required revision-conflict message for a stale action", async () => {
  const user = userEvent.setup();
  render(
    <MemoryRouter
      initialEntries={["/exhibitions/018f89f0-8904-7cc5-b824-2f540120f25f"]}
    >
      <Routes>
        <Route path="/exhibitions/:id" element={<ExhibitionDetailPage />} />
      </Routes>
    </MemoryRouter>,
  );
  await screen.findByText("详情展览");
  await user.click(screen.getByRole("button", { name: "标记为已取消" }));
  expect(await screen.findByRole("alert")).toHaveTextContent(
    "这条记录已被更新，请重新载入后再试。",
  );
});
