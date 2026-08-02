import { describe, expect, it } from "vitest";
import type { ExhibitionDateSummary } from "../../../shared/contracts/exhibition";
import { deriveStatus } from "./derivedStatus";

const range: ExhibitionDateSummary = {
  dateKind: "range",
  startDate: "2026-08-01",
  endDateInclusive: "2026-08-03",
  timeZone: "Asia/Shanghai",
};

describe("derived Exhibition status", () => {
  it("returns date_unknown when no dates are known", () => {
    expect(
      deriveStatus(
        {
          dateKind: "unknown",
          startDate: null,
          endDateInclusive: null,
          timeZone: "Asia/Shanghai",
        },
        Date.UTC(2026, 7, 1),
      ),
    ).toBe("date_unknown");
  });

  it.each([
    [Date.UTC(2026, 6, 31, 15, 59), "upcoming"],
    [Date.UTC(2026, 6, 31, 16, 0), "ongoing"],
    [Date.UTC(2026, 7, 3, 15, 59), "ongoing"],
    [Date.UTC(2026, 7, 3, 16, 0), "ended"],
  ] as const)("uses inclusive local-date boundaries", (instant, expected) => {
    expect(deriveStatus(range, instant)).toBe(expected);
  });

  it("uses each record time zone rather than the Windows time zone", () => {
    const instant = Date.UTC(2026, 6, 31, 16, 30);
    expect(deriveStatus(range, instant)).toBe("ongoing");
    expect(
      deriveStatus({ ...range, timeZone: "America/Los_Angeles" }, instant),
    ).toBe("upcoming");
  });
});
