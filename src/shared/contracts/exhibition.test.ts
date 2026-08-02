import { describe, expect, it } from "vitest";
import invalidDate from "../../../contracts/fixtures/exhibitions/invalid-date.json";
import invalidSourceUrl from "../../../contracts/fixtures/exhibitions/invalid-source-url.json";
import invalidTimeZone from "../../../contracts/fixtures/exhibitions/invalid-time-zone.json";
import validRange from "../../../contracts/fixtures/exhibitions/valid-range.json";
import validSingleDay from "../../../contracts/fixtures/exhibitions/valid-single-day.json";
import validUnknown from "../../../contracts/fixtures/exhibitions/valid-unknown.json";
import { createConfirmedExhibitionRequestSchema } from "./exhibition";

describe("Exhibition shared fixtures", () => {
  it.each([validRange, validSingleDay, validUnknown])(
    "accepts a valid cross-layer request",
    (fixture) => {
      expect(
        createConfirmedExhibitionRequestSchema.safeParse(fixture.request)
          .success,
      ).toBe(true);
    },
  );

  it.each([invalidDate, invalidTimeZone, invalidSourceUrl])(
    "rejects an invalid cross-layer request at the expected field",
    (fixture) => {
      const result = createConfirmedExhibitionRequestSchema.safeParse(
        fixture.request,
      );
      expect(result.success).toBe(false);
      if (result.success) return;
      expect(result.error.issues).toContainEqual(
        expect.objectContaining({
          path: ["exhibition", fixture.expected.field],
          message: fixture.expected.code,
        }),
      );
    },
  );

  it("rejects unknown request keys", () => {
    const request = { ...validRange.request, unexpected: true };
    expect(
      createConfirmedExhibitionRequestSchema.safeParse(request).success,
    ).toBe(false);
  });
});
