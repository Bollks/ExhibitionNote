import { render, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { MemoryRouter } from "react-router";
import { beforeEach, expect, it, vi } from "vitest";
import { AddExhibitionPage } from "./AddExhibitionPage";

const { createConfirmedExhibition, getAppSettings } = vi.hoisted(() => ({
  createConfirmedExhibition: vi.fn(),
  getAppSettings: vi.fn(),
}));
vi.mock("../api/exhibitions", () => ({ createConfirmedExhibition }));
vi.mock("../../settings/api/settings", () => ({ getAppSettings }));

beforeEach(() => {
  createConfirmedExhibition
    .mockReset()
    .mockResolvedValue({ id: "018f89f0-8904-7cc5-b824-2f540120f25f" });
  getAppSettings
    .mockReset()
    .mockResolvedValue({ defaultTimeZone: "Asia/Shanghai" });
});

it("does not write before confirmation and ignores a fast double click", async () => {
  const user = userEvent.setup();
  render(
    <MemoryRouter>
      <AddExhibitionPage />
    </MemoryRouter>,
  );
  await screen.findByLabelText("展览名称");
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
