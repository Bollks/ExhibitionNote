import { Temporal } from "temporal-polyfill";
import { z } from "zod";

export const dateKindSchema = z.enum(["unknown", "single_day", "range"]);
export const lifecycleStatusSchema = z.enum(["active", "cancelled"]);
export const createdViaSchema = z.enum([
  "manual",
  "deepseek_confirmed",
  "json_import",
  "csv_import",
  "package_import",
]);
export const derivedStatusSchema = z.enum([
  "date_unknown",
  "upcoming",
  "ongoing",
  "ended",
]);

export type DateKind = z.infer<typeof dateKindSchema>;
export type LifecycleStatus = z.infer<typeof lifecycleStatusSchema>;
export type CreatedVia = z.infer<typeof createdViaSchema>;
export type DerivedStatus = z.infer<typeof derivedStatusSchema>;

const nullableLimitedText = (maximum: number) =>
  z
    .string()
    .nullable()
    .superRefine((value, context) => {
      if (value !== null && [...value].length > maximum) {
        context.addIssue({ code: "custom", message: "text_too_long" });
      }
    });

function validPlainDate(value: string): boolean {
  if (!/^\d{4}-\d{2}-\d{2}$/.test(value)) return false;
  try {
    return Temporal.PlainDate.from(value).toString() === value;
  } catch {
    return false;
  }
}

function validTimeZone(value: string): boolean {
  try {
    Temporal.Instant.fromEpochMilliseconds(0).toZonedDateTimeISO(value);
    return true;
  } catch {
    return false;
  }
}

function validSourceUrl(value: string): boolean {
  try {
    const parsed = new URL(value);
    return parsed.protocol === "http:" || parsed.protocol === "https:";
  } catch {
    return false;
  }
}

export const confirmedExhibitionInputSchema = z
  .object({
    name: z.string().transform((value) => value.trim()),
    dateKind: dateKindSchema,
    startDate: z.string().nullable(),
    endDateInclusive: z.string().nullable(),
    timeZone: z.string(),
    venueName: nullableLimitedText(1_000),
    address: nullableLimitedText(1_000),
    openingHoursText: nullableLimitedText(2_000),
    ticketPriceText: nullableLimitedText(2_000),
    originalText: z.string(),
    sourceUrl: z.string().nullable(),
    notes: nullableLimitedText(5_000),
  })
  .strict()
  .superRefine((value, context) => {
    if ([...value.name].length < 1 || [...value.name].length > 500) {
      context.addIssue({
        code: "custom",
        path: ["name"],
        message: "invalid_name_length",
      });
    }
    if (new TextEncoder().encode(value.originalText).byteLength > 1_048_576) {
      context.addIssue({
        code: "custom",
        path: ["originalText"],
        message: "original_text_too_large",
      });
    }
    if (!validTimeZone(value.timeZone)) {
      context.addIssue({
        code: "custom",
        path: ["timeZone"],
        message: "invalid_time_zone",
      });
    }
    if (
      value.sourceUrl !== null &&
      ([...value.sourceUrl].length > 2_048 || !validSourceUrl(value.sourceUrl))
    ) {
      context.addIssue({
        code: "custom",
        path: ["sourceUrl"],
        message: "invalid_source_url",
      });
    }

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

    if (value.startDate === null || !validPlainDate(value.startDate)) {
      context.addIssue({
        code: "custom",
        path: ["startDate"],
        message: "invalid_date",
      });
      return;
    }
    if (
      value.endDateInclusive === null ||
      !validPlainDate(value.endDateInclusive)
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

export const creationProvenanceSchema = z.discriminatedUnion("kind", [
  z.object({ kind: z.literal("manual") }).strict(),
  z.object({ kind: z.literal("deepseek"), receiptId: z.uuid() }).strict(),
]);

export const createConfirmedExhibitionRequestSchema = z
  .object({
    exhibition: confirmedExhibitionInputSchema,
    provenance: creationProvenanceSchema,
    sourceImageDraftIds: z.array(z.uuid()),
  })
  .strict();

export type ConfirmedExhibitionInput = z.infer<
  typeof confirmedExhibitionInputSchema
>;
export type CreationProvenance = z.infer<typeof creationProvenanceSchema>;
export type CreateConfirmedExhibitionRequest = z.infer<
  typeof createConfirmedExhibitionRequestSchema
>;

export type ExhibitionDateSummary = Pick<
  ConfirmedExhibitionInput,
  "dateKind" | "startDate" | "endDateInclusive" | "timeZone"
>;

export const exhibitionSchema = z
  .object({
    id: z.uuid(),
    ...confirmedExhibitionInputSchema.shape,
    createdVia: createdViaSchema,
    lifecycleStatus: lifecycleStatusSchema,
    archivedAtMs: z.number().int().nonnegative().nullable(),
    extractionModel: z.string().nullable(),
    extractionSchemaVersion: z.number().int().nonnegative().nullable(),
    confirmedAtMs: z.number().int().nonnegative(),
    revision: z.number().int().min(1),
    createdAtMs: z.number().int().nonnegative(),
    updatedAtMs: z.number().int().nonnegative(),
  })
  .strict();

export const exhibitionCursorSchema = z
  .object({ updatedAtMs: z.number().int().nonnegative(), id: z.uuid() })
  .strict();
export const exhibitionPageSchema = z
  .object({
    items: z.array(exhibitionSchema),
    nextCursor: exhibitionCursorSchema.nullable(),
  })
  .strict();
export const deleteExhibitionResultSchema = z
  .object({ cleanupWarningCount: z.number().int().nonnegative() })
  .strict();

export type Exhibition = z.infer<typeof exhibitionSchema>;
export type ExhibitionCursor = z.infer<typeof exhibitionCursorSchema>;
export type ExhibitionPage = z.infer<typeof exhibitionPageSchema>;

export type ArchiveFilter = "unarchived" | "archived" | "all";
export type ExhibitionListQuery = {
  search: string | null;
  archiveFilter: ArchiveFilter;
  lifecycleStatus: LifecycleStatus | null;
  dateKind: DateKind | null;
  limit: number;
  cursor: ExhibitionCursor | null;
};
export type CalendarRangeQuery = {
  startDate: string;
  endDateExclusive: string;
  includeArchived: boolean;
};
export type UpdateExhibitionRequest = {
  id: string;
  expectedRevision: number;
  exhibition: ConfirmedExhibitionInput;
};
export type SetExhibitionLifecycleRequest = {
  id: string;
  expectedRevision: number;
  lifecycleStatus: LifecycleStatus;
};
export type SetExhibitionArchivedRequest = {
  id: string;
  expectedRevision: number;
  archived: boolean;
};
export type DeleteExhibitionRequest = {
  id: string;
  expectedRevision: number;
};
export type DeleteExhibitionResult = z.infer<
  typeof deleteExhibitionResultSchema
>;
