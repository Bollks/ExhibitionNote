import fixtureText from "../../../contracts/fixtures/command-error.json?raw";
import { describe, expect, it } from "vitest";
import { commandErrorSchema } from "./command";

describe("commandErrorSchema", () => {
  it("strictly parses the shared command error fixture", () => {
    const fixture: unknown = JSON.parse(fixtureText);

    const parsed = commandErrorSchema.parse(fixture);

    expect(parsed.message).toBe("请检查输入内容。");
    expect(parsed.fieldErrors?.name).toBe("名称不能为空。");
    expect(parsed).toEqual(fixture);
  });

  it("rejects unknown fields and empty field errors", () => {
    expect(() =>
      commandErrorSchema.parse({
        code: "validation_failed",
        message: "invalid request",
        retryable: false,
        requestId: "018f89f0-8904-7cc5-b824-2f540120f25f",
        fieldErrors: { name: "" },
        unexpected: true,
      }),
    ).toThrow();
  });

  it("accepts omitted field errors and rejects null field errors", () => {
    const errorWithoutFieldErrors = {
      code: "internal_error",
      message: "Unable to restore the main window.",
      retryable: false,
      requestId: "018f89f0-8904-7cc5-b824-2f540120f25f",
    };

    expect(commandErrorSchema.parse(errorWithoutFieldErrors)).toEqual(
      errorWithoutFieldErrors,
    );
    expect(() =>
      commandErrorSchema.parse({
        ...errorWithoutFieldErrors,
        fieldErrors: null,
      }),
    ).toThrow();
  });
});
