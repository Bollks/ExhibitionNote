import { z } from "zod";

export const commandErrorSchema = z
  .object({
    code: z.string(),
    message: z.string(),
    retryable: z.boolean(),
    requestId: z.uuid(),
    fieldErrors: z.record(z.string(), z.string().min(1)).optional(),
  })
  .strict();

export type CommandError = z.infer<typeof commandErrorSchema>;
