import { cleanup, render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, describe, expect, it } from "vitest";
import { invokeMock } from "../test/tauri";
import { App } from "./App";

function renderAppAt(path: string) {
  window.location.hash = path;
  return render(<App />);
}

describe("AppShell", () => {
  afterEach(() => {
    cleanup();
  });

  beforeEach(() => {
    invokeMock.mockReset();
    invokeMock.mockResolvedValue({
      mode: "ready",
      generationId: "018f89f0-8904-7cc5-b824-2f540120f25f",
    });
  });

  it("offers the four primary destinations", async () => {
    renderAppAt("/calendar");

    expect(await screen.findByRole("link", { name: "日历" })).toHaveAttribute(
      "aria-current",
      "page",
    );
    expect(screen.getByRole("link", { name: "展览列表" })).toBeVisible();
    expect(screen.getByRole("link", { name: "添加展览" })).toBeVisible();
    expect(screen.getByRole("link", { name: "设置" })).toBeVisible();
  });

  it("supports keyboard navigation to each destination", async () => {
    const user = userEvent.setup();
    renderAppAt("/calendar");

    await screen.findByRole("heading", { name: "日历" });
    await user.tab();
    expect(screen.getByRole("link", { name: "跳至主要内容" })).toHaveFocus();

    await user.tab();
    expect(screen.getByRole("link", { name: "日历" })).toHaveFocus();
    await user.tab();
    expect(screen.getByRole("link", { name: "展览列表" })).toHaveFocus();
    await user.keyboard("{Enter}");

    expect(
      await screen.findByRole("heading", { name: "展览列表" }),
    ).toBeVisible();
    expect(screen.getByRole("link", { name: "展览列表" })).toHaveAttribute(
      "aria-current",
      "page",
    );
  });

  it("shows a loading state while startup status is loading", () => {
    invokeMock.mockReturnValue(new Promise(() => undefined));
    renderAppAt("/settings");

    expect(screen.getByRole("status")).toHaveTextContent("正在启动应用");
    expect(
      screen.queryByRole("heading", { name: "设置" }),
    ).not.toBeInTheDocument();
  });

  it("shows a sanitized startup error when the IPC call fails", async () => {
    invokeMock.mockRejectedValue(new Error("private IPC detail"));
    renderAppAt("/settings");

    const alert = await screen.findByRole("alert");
    expect(alert).toHaveTextContent("无法启动应用");
    expect(alert).not.toHaveTextContent("private IPC detail");
  });
});
