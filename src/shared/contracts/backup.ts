import { z } from "zod";

export const backupSummarySchema = z.object({
  fileName: z.string().min(1),
  kind: z.enum([
    "automatic",
    "manual",
    "pre_migration",
    "pre_import",
    "pre_restore",
  ]),
  createdAtMs: z.number().int().nonnegative(),
  byteCount: z.number().int().nonnegative(),
  verified: z.boolean(),
});

export type BackupSummary = z.infer<typeof backupSummarySchema>;
