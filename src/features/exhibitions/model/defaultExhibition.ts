import type { ConfirmedExhibitionInput } from "../../../shared/contracts/exhibition";

export function emptyExhibitionInput(
  timeZone: string,
): ConfirmedExhibitionInput {
  return {
    name: "",
    dateKind: "unknown",
    startDate: null,
    endDateInclusive: null,
    timeZone,
    venueName: null,
    address: null,
    openingHoursText: null,
    ticketPriceText: null,
    originalText: "",
    sourceUrl: null,
    notes: null,
  };
}
