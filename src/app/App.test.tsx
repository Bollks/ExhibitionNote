import { render, screen } from "@testing-library/react";
import { describe, expect, it } from "vitest";
import { App } from "./App";

describe("App", () => {
  it("shows the local exhibition shell", () => {
    render(<App />);
    expect(
      screen.getByRole("heading", { name: "ExhibitionNote" }),
    ).toBeVisible();
    expect(screen.getByText("鏈湴灞曡绠＄悊")).toBeVisible();
  });
});
