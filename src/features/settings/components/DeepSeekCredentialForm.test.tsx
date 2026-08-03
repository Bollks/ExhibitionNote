import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, expect, it, vi } from "vitest";
import { DeepSeekCredentialForm } from "./DeepSeekCredentialForm";

const { getStatus, setKey, clearKey } = vi.hoisted(() => ({
  getStatus: vi.fn(),
  setKey: vi.fn(),
  clearKey: vi.fn(),
}));

vi.mock("../api/credentials", () => ({
  getDeepSeekCredentialStatus: getStatus,
  setDeepSeekApiKey: setKey,
  clearDeepSeekApiKey: clearKey,
}));

beforeEach(() => {
  vi.clearAllMocks();
  getStatus.mockResolvedValue({ configured: false });
  setKey.mockResolvedValue({ configured: true });
  clearKey.mockResolvedValue({ configured: false });
});

it("shows status without ever prefilling or retaining the API key", async () => {
  const user = userEvent.setup();
  const key = "sk-test-do-not-retain";
  render(<DeepSeekCredentialForm />);
  expect(await screen.findByText(/未配置/)).toBeInTheDocument();
  expect(
    screen.getByPlaceholderText("在此粘贴 DeepSeek API Key"),
  ).toBeVisible();
  await user.type(screen.getByLabelText("API Key"), key);
  await user.dblClick(screen.getByRole("button", { name: "保存 API Key" }));
  expect(setKey).toHaveBeenCalledTimes(1);
  expect(setKey).toHaveBeenCalledWith(key);
  expect(await screen.findByText(/已配置/)).toBeInTheDocument();
  expect(screen.queryByDisplayValue(key)).not.toBeInTheDocument();
});

it("requires explicit confirmation before clearing", async () => {
  getStatus.mockResolvedValue({ configured: true });
  vi.spyOn(window, "confirm")
    .mockReturnValueOnce(false)
    .mockReturnValueOnce(true);
  const user = userEvent.setup();
  render(<DeepSeekCredentialForm />);
  const button = await screen.findByRole("button", { name: "清除 API Key" });
  await user.click(button);
  expect(clearKey).not.toHaveBeenCalled();
  await user.click(button);
  expect(clearKey).toHaveBeenCalledTimes(1);
  expect(await screen.findByText(/未配置/)).toBeInTheDocument();
});
