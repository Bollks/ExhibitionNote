import { z } from "zod";

export const EXTRACTION_SCHEMA_VERSION = 1 as const;

export const analyzeExhibitionTextResponseSchema = z
  .object({
    requestId: z.uuid(),
    model: z.string().min(1),
    schemaVersion: z.literal(EXTRACTION_SCHEMA_VERSION),
    candidate: z.unknown(),
  })
  .strict();

export type AnalyzeExhibitionTextResponse = z.infer<
  typeof analyzeExhibitionTextResponseSchema
>;
