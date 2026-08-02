import type { EventInput } from "@fullcalendar/react";
import type { Exhibition } from "../../shared/contracts/exhibition";
import { inclusiveEndToExclusive } from "../../shared/lib/plainDate";

export function exhibitionToCalendarEvent(
  exhibition: Exhibition,
): EventInput | null {
  if (
    exhibition.dateKind === "unknown" ||
    exhibition.startDate === null ||
    exhibition.endDateInclusive === null
  ) {
    return null;
  }
  const cancelled = exhibition.lifecycleStatus === "cancelled";
  return {
    id: exhibition.id,
    title: `${cancelled ? "[已取消] " : ""}${exhibition.name}`,
    start: exhibition.startDate,
    end: inclusiveEndToExclusive(exhibition.endDateInclusive),
    allDay: true,
    extendedProps: { cancelled },
  };
}
