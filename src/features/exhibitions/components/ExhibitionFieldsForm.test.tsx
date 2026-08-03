import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { describe, expect, it, vi } from "vitest";
import type { ConfirmedExhibitionInput } from "../../../shared/contracts/exhibition";
import { ExhibitionFieldsForm } from "./ExhibitionFieldsForm";

const defaults: ConfirmedExhibitionInput = {
  name: "测试展览",
  dateKind: "range",
  startDate: "2026-08-01",
  endDateInclusive: "2026-08-03",
  timeZone: "Asia/Shanghai",
  venueName: null,
  address: null,
  openingHoursText: null,
  ticketPriceText: null,
  originalText: "",
  sourceUrl: null,
  notes: null,
};

describe("ExhibitionFieldsForm", () => {
  it("supports unknown, single-day and range modes", async () => {
    const user = userEvent.setup();
    render(
      <ExhibitionFieldsForm defaultValues={defaults} onSubmit={vi.fn()} />,
    );

    expect(screen.getByLabelText("场馆或具体地点")).toBeInTheDocument();
    expect(
      screen.getByLabelText("详细地址（原文没有则留空）"),
    ).toBeInTheDocument();
    await user.selectOptions(screen.getByLabelText("展期类型"), "unknown");
    expect(screen.queryByLabelText("开始日期")).not.toBeInTheDocument();
    await user.selectOptions(screen.getByLabelText("展期类型"), "single_day");
    expect(screen.getByLabelText("展览日期")).toBeInTheDocument();
    await user.selectOptions(screen.getByLabelText("展期类型"), "range");
    expect(screen.getByLabelText("开始日期")).toBeInTheDocument();
    expect(screen.getByLabelText("结束日期（包含当天）")).toBeInTheDocument();
  });

  it("shows source URL validation and submits normalized values", async () => {
    const user = userEvent.setup();
    const onSubmit = vi.fn().mockResolvedValue(undefined);
    render(
      <ExhibitionFieldsForm defaultValues={defaults} onSubmit={onSubmit} />,
    );
    await user.type(screen.getByLabelText("来源链接"), "ftp://example.com");
    expect(screen.getByRole("button", { name: "确认保存" })).toBeDisabled();
    await user.clear(screen.getByLabelText(/来源链接/));
    await user.click(screen.getByRole("button", { name: "确认保存" }));
    expect(onSubmit).toHaveBeenCalledWith(
      expect.objectContaining({ name: "测试展览", sourceUrl: null }),
    );
  });
});
