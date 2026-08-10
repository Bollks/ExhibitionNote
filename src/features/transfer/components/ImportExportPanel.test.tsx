import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, expect, it } from "vitest";
import { invokeMock } from "../../../test/tauri";
import { ImportExportPanel } from "./ImportExportPanel";

beforeEach(() => {
  invokeMock.mockReset().mockImplementation((command: string) => {
    if (command === "preview_import") {
      return Promise.resolve({
        sessionId: "018f89f0-8904-7cc5-b824-2f540120f25f",
        fileName: "exhibitions.json",
        totalCount: 2,
        newCount: 1,
        duplicateCount: 0,
        conflictCount: 1,
        rows: [
          {
            id: "018f89f0-8904-7cc5-b824-2f540120f260",
            name: "新增展览",
            disposition: "new",
          },
          {
            id: "018f89f0-8904-7cc5-b824-2f540120f261",
            name: "冲突展览",
            disposition: "conflict",
          },
        ],
      });
    }
    if (command === "commit_import") {
      return Promise.resolve({ importedCount: 1, skippedCount: 1 });
    }
    return Promise.resolve(undefined);
  });
});

it("previews conflicts before the user confirms any import", async () => {
  const user = userEvent.setup();
  render(<ImportExportPanel />);
  await user.click(screen.getByRole("button", { name: "导入 JSON" }));
  expect(await screen.findByRole("dialog", { name: "导入预览" })).toBeVisible();
  expect(screen.getByText(/新增 1 条/)).toBeVisible();
  expect(invokeMock).not.toHaveBeenCalledWith(
    "commit_import",
    expect.anything(),
  );
  await user.click(screen.getByRole("button", { name: "确认导入" }));
  expect(await screen.findByText(/导入完成：新增 1 条/)).toBeVisible();
});
