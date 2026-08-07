import { z } from "zod";

export const exportResultSchema = z.object({
  fileName: z.string(),
  byteCount: z.number().int().nonnegative(),
  recordCount: z.number().int().nonnegative(),
  sha256: z.string().regex(/^[a-f0-9]{64}$/),
});

export const importSessionSchema = z.object({
  sessionId: z.uuid(),
  fileName: z.string(),
  totalCount: z.number().int().nonnegative(),
  newCount: z.number().int().nonnegative(),
  duplicateCount: z.number().int().nonnegative(),
  conflictCount: z.number().int().nonnegative(),
  rows: z.array(
    z.object({
      id: z.uuid(),
      name: z.string(),
      disposition: z.enum(["new", "duplicate", "conflict"]),
    }),
  ),
});

export const importCommitResultSchema = z.object({
  importedCount: z.number().int().nonnegative(),
  skippedCount: z.number().int().nonnegative(),
});

export type ImportSession = z.infer<typeof importSessionSchema>;
export type ImportKind = "json" | "csv";
export type ConflictAction = "skip" | "importAsCopy";
