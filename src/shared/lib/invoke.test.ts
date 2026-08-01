import { afterEach, describe, expect, it } from "vitest";
import { getAppInfo } from "../../features/settings/api/appInfo";
import { invokeMock } from "../../test/tauri";

describe("getAppInfo", () => {
  afterEach(() => {
    invokeMock.mockReset();
  });

  it("returns a validated app info response", async () => {
    invokeMock.mockResolvedValueOnce({
      appVersion: "0.1.0",
      platform: "windows",
    });

    await expect(getAppInfo()).resolves.toEqual({
      appVersion: "0.1.0",
      platform: "windows",
    });
    expect(invokeMock).toHaveBeenCalledWith("get_app_info", undefined);
  });

  it.each([
    ["malformed success", { appVersion: 1, platform: "windows" }],
    ["unknown failure", new Error("secret internal detail")],
  ])("normalizes %s", async (_name, result) => {
    invokeMock.mockImplementationOnce(() =>
      result instanceof Error
        ? Promise.reject(result)
        : Promise.resolve(result),
    );

    await expect(getAppInfo()).rejects.toMatchObject({
      code: "unexpected_command_error",
      retryable: false,
    });
  });

  it("preserves a structured command rejection", async () => {
    const error = {
      code: "validation_failed",
      message: "invalid request",
      retryable: false,
      requestId: "018f89f0-8904-7cc5-b824-2f540120f25f",
      fieldErrors: { name: "must not be empty" },
    };
    invokeMock.mockRejectedValueOnce(error);

    await expect(getAppInfo()).rejects.toEqual(error);
  });
});
