import extraKey from "../../../../contracts/fixtures/extraction/extra-key.json";
import invalidDate from "../../../../contracts/fixtures/extraction/invalid-calendar-date.json";
import missingKey from "../../../../contracts/fixtures/extraction/missing-key.json";
import nullName from "../../../../contracts/fixtures/extraction/null-name-candidate.json";
import valid from "../../../../contracts/fixtures/extraction/valid-candidate.json";
import { confirmedExhibitionInputSchema } from "../../../shared/contracts/exhibition";
import { describe, expect, it } from "vitest";
import {
  candidateToConfirmedDefaults,
  exhibitionCandidateSchema,
} from "./candidate";

describe("exhibition extraction candidate", () => {
  it("accepts valid candidates and permits a temporarily unknown name", () => {
    expect(exhibitionCandidateSchema.safeParse(valid.candidate).success).toBe(
      true,
    );
    const parsed = exhibitionCandidateSchema.parse(nullName.candidate);
    expect(parsed.name).toBeNull();
    expect(
      confirmedExhibitionInputSchema.safeParse({
        ...candidateToConfirmedDefaults(parsed, "原文", "Asia/Shanghai"),
        name: null,
      }).success,
    ).toBe(false);
  });

  it("requires exactly the ten candidate fields", () => {
    expect(
      exhibitionCandidateSchema.safeParse(missingKey.candidate).success,
    ).toBe(false);
    expect(
      exhibitionCandidateSchema.safeParse(extraKey.candidate).success,
    ).toBe(false);
  });

  it("rejects calendar dates that do not exist", () => {
    const result = exhibitionCandidateSchema.safeParse(invalidDate.candidate);
    expect(result.success).toBe(false);
    if (!result.success)
      expect(result.error.issues[0]?.path).toEqual(["startDate"]);
  });

  it("converts a candidate into editable confirmed defaults without a source URL", () => {
    const defaults = candidateToConfirmedDefaults(
      exhibitionCandidateSchema.parse(valid.candidate),
      "用户粘贴的原文",
      "Asia/Shanghai",
    );
    expect(defaults).toMatchObject({
      name: "城市光影艺术展",
      originalText: "用户粘贴的原文",
      timeZone: "Asia/Shanghai",
      sourceUrl: null,
    });
  });
});
