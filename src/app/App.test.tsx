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
    invokeMock.mockResolvedValue({
      mode: "ready",
      generationId: "018f89f0-8904-7cc5-b824-2f540120f25f",
    });
  });

  it("redirects the root route to the calendar", async () => {
    render(<App />);

    expect(await screen.findByRole("heading", { name: "日历" })).toBeVisible();
  });
});
