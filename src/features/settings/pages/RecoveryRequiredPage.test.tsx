import { render, screen } from "@testing-library/react";
import { describe, expect, it } from "vitest";
import { AppRoutes } from "../../../app/routes";

describe("RecoveryRequiredPage", () => {
  it("does not mount business routes or offer destructive reset actions", () => {
    window.location.hash = "#/calendar";
    render(
      <AppRoutes
        startupState={{
          mode: "recovery_required",
          reason: "data_traces_without_marker",
        }}
      />,
    );

    expect(screen.getByRole("heading", { name: "需要恢复数据" })).toBeVisible();
    expect(screen.queryByRole("navigation")).not.toBeInTheDocument();
    expect(
      screen.queryByRole("heading", { name: "日历" }),
    ).not.toBeInTheDocument();
    expect(screen.queryByText(/创建新数据库/i)).not.toBeInTheDocument();
    expect(screen.getByText(/验证过的恢复选项/)).toBeVisible();
  });
});
