import { render, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, expect, it } from "vitest";
import { invokeMock } from "../../../test/tauri";
import { BackupRestorePanel } from "./BackupRestorePanel";

beforeEach(() => {
  invokeMock.mockReset().mockImplementation((command: string) => {
    if (command === "list_backups") return Promise.resolve([]);
    if (command === "create_manual_backup")
      return Promise.resolve({
        fileName:
          "backup-manual-1-018f89f0-8904-7cc5-b824-2f540120f25f.exhibitionnote.zip",
        kind: "manual",
        createdAtMs: 1,
        byteCount: 100,
        verified: true,
      });
    return Promise.resolve(undefined);
  });
});

it("creates a verified manual backup without accepting a path", async () => {
  const user = userEvent.setup();
  render(<BackupRestorePanel />);
  await screen.findByText("还没有可用备份。");
  await user.click(screen.getByRole("button", { name: "立即备份" }));
  await waitFor(() =>
    expect(invokeMock).toHaveBeenCalledWith("create_manual_backup", undefined),
  );
  expect(await screen.findByText("手动备份已创建并通过校验。")).toBeVisible();
});
