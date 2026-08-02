import { expect, test } from "@playwright/test";
import { installMockTauri } from "./support/mockTauri";

test("manual Exhibition journey (UI integration only)", async ({ page }) => {
  await page.addInitScript(installMockTauri);
  page.on("dialog", (dialog) => dialog.accept());
  await page.goto("/");

  await page.getByRole("link", { name: "添加展览" }).click();
  await page.getByLabel("展览名称").fill("八月艺术展");
  await page.getByLabel("展期类型").selectOption("range");
  await page.getByLabel("开始日期").fill("2026-08-03");
  await page.getByLabel("结束日期（包含当天）").fill("2026-08-06");
  await page.getByLabel("场馆名称").fill("城市美术馆");
  await page.getByRole("button", { name: "确认保存" }).click();
  await expect(page.getByRole("heading", { name: "八月艺术展" })).toBeVisible();

  await page.getByRole("link", { name: "展览列表" }).click();
  await expect(page.getByText("八月艺术展", { exact: true })).toBeVisible();
  await page.getByRole("link", { name: "日历" }).click();
  await expect(page.getByText("八月艺术展", { exact: true })).toBeVisible();
  const eventBar = page
    .locator('[role="button"]')
    .filter({ hasText: "八月艺术展" })
    .first();
  await expect(eventBar).toBeVisible();
  const eventBox = await eventBar.boundingBox();
  expect(eventBox?.width).toBeGreaterThan(300);
  await expect(eventBar).not.toHaveCSS("background-color", "rgba(0, 0, 0, 0)");

  await page.getByRole("link", { name: "展览列表" }).click();
  await page.getByText("八月艺术展", { exact: true }).click();
  await page.getByRole("link", { name: "编辑" }).click();
  await page.getByLabel("展览名称").fill("八月艺术展（修订）");
  await page.getByRole("button", { name: "保存修改" }).click();
  await expect(
    page.getByRole("heading", { name: "八月艺术展（修订）" }),
  ).toBeVisible();

  await page.getByRole("button", { name: "标记为已取消" }).click();
  await expect(
    page.getByRole("heading", { name: "[已取消] 八月艺术展（修订）" }),
  ).toBeVisible();

  await page.getByRole("button", { name: "归档", exact: true }).click();
  await page.getByRole("link", { name: "展览列表" }).click();
  await expect(
    page.getByText("八月艺术展（修订）", { exact: true }),
  ).toHaveCount(0);

  await page.getByLabel("归档筛选").selectOption("archived");
  await page.getByText("[已取消] 八月艺术展（修订）", { exact: true }).click();
  await page.getByRole("button", { name: "取消归档" }).click();
  await page.getByRole("link", { name: "展览列表" }).click();
  await expect(
    page.getByText("[已取消] 八月艺术展（修订）", { exact: true }),
  ).toBeVisible();
});
