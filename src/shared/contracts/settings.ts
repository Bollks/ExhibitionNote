import { z } from "zod";

const backupPolicySchema = z
  .object({
    automaticIntervalHours: z.literal(24),
    dailyRetention: z.number().int().min(1).max(100),
    weeklyRetention: z.number().int().min(1).max(100),
    safetyRetention: z.number().int().min(1).max(100),
  })
  .strict();
const ocrBenchmarkSummarySchema = z
  .object({
    passed: z.boolean(),
    measuredAtMs: z.number().int().min(0),
    reportSha256: z.string().regex(/^[0-9a-fA-F]{64}$/),
  })
  .strict();

export const appSettingsSchema = z
  .object({
    defaultTimeZone: z.string().min(1),
    deepseekModel: z.string().trim().min(1).max(200),
    backupPolicy: backupPolicySchema,
    deepseekNoticeAcknowledged: z.boolean(),
    ocrBenchmarkResult: ocrBenchmarkSummarySchema.nullable(),
  })
  .strict();
export const updateAppSettingsRequestSchema = appSettingsSchema;
export type AppSettings = z.infer<typeof appSettingsSchema>;
export type UpdateAppSettingsRequest = z.infer<
  typeof updateAppSettingsRequestSchema
>;
