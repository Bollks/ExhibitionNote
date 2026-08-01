import { cleanup, render, screen } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it } from "vitest";
import { invokeMock } from "../test/tauri";
import { App } from "./App";

describe("App", () => {
  afterEach(() => {
    cleanup();
  });

  beforeEach(() => {
    window.location.hash = "/";
    invokeMock.mockReset();
    invokeMock.mockResolvedValue({ appVersion: "0.1.0", platform: "windows" });
  });

  it("redirects the root route to the calendar", async () => {
    render(<App />);

    expect(await screen.findByRole("heading", { name: "日历" })).toBeVisible();
  });
});
