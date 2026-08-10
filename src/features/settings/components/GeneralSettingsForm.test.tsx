import { cleanup, render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, describe, expect, it, vi } from "vitest";
import { GeneralSettingsForm } from "./GeneralSettingsForm";

const settings = {
  defaultTimeZone: "Asia/Shanghai",
  deepseekModel: "deepseek-v4-flash",
  backupPolicy: {
    automaticIntervalHours: 24 as const,
    dailyRetention: 7,
    weeklyRetention: 4,
    safetyRetention: 3,
  },
  deepseekNoticeAcknowledged: false,
  ocrBenchmarkResult: null,
};

describe("GeneralSettingsForm", () => {
  afterEach(cleanup);
  it("submits one validated update even when save is clicked twice", async () => {
    const user = userEvent.setup();
    let complete!: () => void;
    const onSave = vi.fn(
      () =>
        new Promise<typeof settings>((resolve) => {
          complete = () => resolve(settings);
        }),
    );
    render(<GeneralSettingsForm initialSettings={settings} onSave={onSave} />);

    await user.clear(screen.getByLabelText("默认时区"));
    await user.type(screen.getByLabelText("默认时区"), "Europe/Paris");
    await user.dblClick(screen.getByRole("button", { name: "保存设置" }));

    expect(onSave).toHaveBeenCalledTimes(1);
    expect(screen.getByRole("button", { name: "正在保存" })).toBeDisabled();
    complete();
  });

  it("does not submit an invalid local form", async () => {
    const user = userEvent.setup();
    const onSave = vi.fn();
    render(<GeneralSettingsForm initialSettings={settings} onSave={onSave} />);

    await user.clear(screen.getByLabelText("每日保留份数"));
    await user.type(screen.getByLabelText("每日保留份数"), "0");
    await user.click(screen.getByRole("button", { name: "保存设置" }));

    expect(onSave).not.toHaveBeenCalled();
    expect(
      screen.getByText("每日保留份数必须在 1 到 100 之间。"),
    ).toBeVisible();
  });

  it("explains the active automatic and safety retention policy", () => {
    render(<GeneralSettingsForm initialSettings={settings} onSave={vi.fn()} />);

    expect(screen.getByText("自动备份策略")).toBeVisible();
    expect(screen.getByText(/每 30 分钟检查一次/)).toBeVisible();
    expect(
      screen.getByText(/最近若干个不同日期，各保留当天最新的一份/),
    ).toBeVisible();
    expect(screen.getByText(/数据库升级、导入或恢复前生成/)).toBeVisible();
  });
});
