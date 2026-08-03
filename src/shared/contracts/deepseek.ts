import { z } from "zod";

export const EXTRACTION_SCHEMA_VERSION = 1 as const;

export const analyzeExhibitionTextResponseSchema = z
  .object({
    requestId: z.uuid(),
    receiptId: z.uuid(),
    model: z.string().min(1),
    systemFingerprint: z.string().nullable(),
    attemptCount: z.union([z.literal(1), z.literal(2)]),
    schemaVersion: z.literal(EXTRACTION_SCHEMA_VERSION),
    candidate: z.unknown(),
  })
  .strict();

export type AnalyzeExhibitionTextResponse = z.infer<
  typeof analyzeExhibitionTextResponseSchema
>;

export const deepSeekConnectionStatusSchema = z
  .object({ model: z.string().min(1), available: z.boolean() })
  .strict();

export type DeepSeekConnectionStatus = z.infer<
  typeof deepSeekConnectionStatusSchema
>;
