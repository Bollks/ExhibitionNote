import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { expect, it, vi } from "vitest";
import { DeepSeekConnectionTest } from "./DeepSeekConnectionTest";

const { testConnection } = vi.hoisted(() => ({ testConnection: vi.fn() }));
vi.mock("../../extraction/api/deepseek", () => ({
  testDeepSeekConnection: testConnection,
}));

it("does not call DeepSeek without a configured key", () => {
  render(<DeepSeekConnectionTest configured={false} />);
  expect(screen.getByText("请先保存 API Key")).toBeInTheDocument();
  expect(testConnection).not.toHaveBeenCalled();
});

it("tests once on rapid clicks and reports model availability", async () => {
  testConnection.mockResolvedValue({
    model: "deepseek-v4-flash",
    available: true,
  });
  const user = userEvent.setup();
  render(<DeepSeekConnectionTest configured />);
  await user.dblClick(
    screen.getByRole("button", { name: "测试 DeepSeek 连接" }),
  );
  expect(testConnection).toHaveBeenCalledTimes(1);
  expect(
    await screen.findByText(/deepseek-v4-flash：连接成功/),
  ).toBeInTheDocument();
});

it("shows the sanitized invalid-key message", async () => {
  testConnection.mockRejectedValue({ code: "deepseek_api_key_invalid" });
  const user = userEvent.setup();
  render(<DeepSeekConnectionTest configured />);
  await user.click(screen.getByRole("button", { name: "测试 DeepSeek 连接" }));
  expect(await screen.findByText("API Key 无效")).toBeInTheDocument();
});
