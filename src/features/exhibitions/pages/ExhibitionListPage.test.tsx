import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { MemoryRouter } from "react-router";
import { beforeEach, expect, it, vi } from "vitest";
import { ExhibitionListPage } from "./ExhibitionListPage";

const { listExhibitions } = vi.hoisted(() => ({ listExhibitions: vi.fn() }));
vi.mock("../api/exhibitions", () => ({ listExhibitions }));

beforeEach(() => {
  listExhibitions.mockReset().mockResolvedValue({
    items: [
      {
        id: "018f89f0-8904-7cc5-b824-2f540120f25f",
        name: "已取消展览",
        lifecycleStatus: "cancelled",
        dateKind: "unknown",
        startDate: null,
        endDateInclusive: null,
        timeZone: "Asia/Shanghai",
        venueName: null,
      },
    ],
    nextCursor: null,
  });
});

it("shows cancelled text and sends search and archive filters", async () => {
  const user = userEvent.setup();
  render(
    <MemoryRouter>
      <ExhibitionListPage />
    </MemoryRouter>,
  );
  expect(await screen.findByText("[已取消] 已取消展览")).toBeInTheDocument();
  await user.type(screen.getByLabelText("搜索展览"), "艺术馆");
  await user.selectOptions(screen.getByLabelText("归档筛选"), "all");
  await user.click(screen.getByRole("button", { name: "搜索" }));
  expect(listExhibitions).toHaveBeenLastCalledWith(
    expect.objectContaining({ search: "艺术馆", archiveFilter: "all" }),
  );
});
