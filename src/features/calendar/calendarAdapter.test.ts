import { describe, expect, it } from "vitest";
import type { Exhibition } from "../../shared/contracts/exhibition";
import { exhibitionToCalendarEvent } from "./calendarAdapter";

function exhibition(overrides: Partial<Exhibition> = {}): Exhibition {
  return {
    id: "018f89f0-8904-7cc5-b824-2f540120f25f",
    name: "跨月展览",
    dateKind: "range",
    startDate: "2026-07-30",
    endDateInclusive: "2026-08-02",
    timeZone: "Asia/Shanghai",
    venueName: null,
    address: null,
    openingHoursText: null,
    ticketPriceText: null,
    originalText: "",
    sourceUrl: null,
    notes: null,
    createdVia: "manual",
    lifecycleStatus: "active",
    archivedAtMs: null,
    extractionModel: null,
    extractionSchemaVersion: null,
    confirmedAtMs: 1,
    revision: 1,
    createdAtMs: 1,
    updatedAtMs: 1,
    ...overrides,
  };
}

describe("calendar adapter", () => {
  it("converts an inclusive range to a next-day exclusive event", () => {
    expect(exhibitionToCalendarEvent(exhibition())).toMatchObject({
      id: "018f89f0-8904-7cc5-b824-2f540120f25f",
      start: "2026-07-30",
      end: "2026-08-03",
      allDay: true,
      title: "跨月展览",
    });
  });

  it("omits undated records and labels cancellation in text", () => {
    expect(
      exhibitionToCalendarEvent(
        exhibition({
          dateKind: "unknown",
          startDate: null,
          endDateInclusive: null,
        }),
      ),
    ).toBeNull();
    expect(
      exhibitionToCalendarEvent(exhibition({ lifecycleStatus: "cancelled" })),
    ).toMatchObject({ title: "[已取消] 跨月展览" });
  });
});
