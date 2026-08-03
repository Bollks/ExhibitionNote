import { Temporal } from "temporal-polyfill";
import { z } from "zod";
import {
  dateKindSchema,
  type ConfirmedExhibitionInput,
} from "../../../shared/contracts/exhibition";

const nullableLimitedText = (maximum: number) =>
  z.string().max(maximum).nullable();

function isPlainDate(value: string): boolean {
  if (!/^\d{4}-\d{2}-\d{2}$/.test(value)) return false;
  try {
    return Temporal.PlainDate.from(value).toString() === value;
  } catch {
    return false;
  }
}

export const exhibitionCandidateSchema = z
  .object({
    name: nullableLimitedText(500),
    dateKind: dateKindSchema,
    startDate: z.string().nullable(),
    endDateInclusive: z.string().nullable(),
    venueName: nullableLimitedText(1_000),
    address: nullableLimitedText(1_000),
    openingHoursText: nullableLimitedText(2_000),
    ticketPriceText: nullableLimitedText(2_000),
    notes: nullableLimitedText(5_000),
    warnings: z.array(z.string().min(1).max(500)).max(20),
  })
  .strict()
  .superRefine((value, context) => {
    if (value.dateKind === "unknown") {
      if (value.startDate !== null || value.endDateInclusive !== null) {
        context.addIssue({
          code: "custom",
          path: ["startDate"],
          message: "dates_must_be_empty",
        });
      }
      return;
    }
    if (value.startDate === null || !isPlainDate(value.startDate)) {
      context.addIssue({
        code: "custom",
        path: ["startDate"],
        message: "invalid_date",
      });
      return;
    }
    if (
      value.endDateInclusive === null ||
      !isPlainDate(value.endDateInclusive)
    ) {
      context.addIssue({
        code: "custom",
        path: ["endDateInclusive"],
        message: "invalid_date",
      });
      return;
    }
    if (
      value.dateKind === "single_day" &&
      value.startDate !== value.endDateInclusive
    ) {
      context.addIssue({
        code: "custom",
        path: ["endDateInclusive"],
        message: "single_day_dates_must_match",
      });
    }
    if (
      value.dateKind === "range" &&
      value.endDateInclusive < value.startDate
    ) {
      context.addIssue({
        code: "custom",
        path: ["endDateInclusive"],
        message: "end_date_before_start",
      });
    }
  });

export type ExhibitionCandidate = z.infer<typeof exhibitionCandidateSchema>;

export function candidateToConfirmedDefaults(
  candidate: ExhibitionCandidate,
  originalText: string,
  timeZone: string,
): ConfirmedExhibitionInput {
  return {
    name: candidate.name ?? "",
    dateKind: candidate.dateKind,
    startDate: candidate.startDate,
    endDateInclusive: candidate.endDateInclusive,
    timeZone,
    venueName: candidate.venueName,
    address: candidate.address,
    openingHoursText: candidate.openingHoursText,
    ticketPriceText: candidate.ticketPriceText,
    originalText,
    sourceUrl: null,
    notes: candidate.notes,
  };
}
