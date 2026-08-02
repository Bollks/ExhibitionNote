import { describe, expect, it } from "vitest";
import {
  inclusiveEndToExclusive,
  isValidPlainDate,
  localDateAt,
} from "./plainDate";

describe("plain-date helpers", () => {
  it("converts inclusive leap-day and year-end dates to exclusive ends", () => {
    expect(inclusiveEndToExclusive("2028-02-29")).toBe("2028-03-01");
    expect(inclusiveEndToExclusive("2026-12-31")).toBe("2027-01-01");
  });

  it("rejects impossible or non-canonical dates", () => {
    expect(isValidPlainDate("2026-02-30")).toBe(false);
    expect(isValidPlainDate("2026-2-03")).toBe(false);
    expect(isValidPlainDate("2028-02-29")).toBe(true);
  });

  it("derives the date in the record time zone", () => {
    const instant = Date.UTC(2026, 6, 31, 16, 30);
    expect(localDateAt(instant, "Asia/Shanghai")).toBe("2026-08-01");
    expect(localDateAt(instant, "America/Los_Angeles")).toBe("2026-07-31");
  });
});
