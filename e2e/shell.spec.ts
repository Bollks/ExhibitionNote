import { expect, test } from "@playwright/test";
import { installMockTauri } from "./support/mockTauri";

test("navigates through the desktop shell", async ({ page }) => {
  await page.addInitScript(installMockTauri);
  await page.goto("/");
  await expect(page.getByRole("heading", { name: "日历" })).toBeVisible();
  await page.getByRole("link", { name: "添加展览" }).click();
  await expect(page.getByRole("heading", { name: "添加展览" })).toBeVisible();
  await page.getByRole("link", { name: "设置" }).click();
  await expect(page.getByRole("heading", { name: "设置" })).toBeVisible();
});
