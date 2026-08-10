import { z } from "zod";

export const restoreResultSchema = z.object({
  restartRequired: z.boolean(),
  restoredBackupFileName: z.string().min(1),
});

export type RestoreResult = z.infer<typeof restoreResultSchema>;
