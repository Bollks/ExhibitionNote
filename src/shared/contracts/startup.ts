import { z } from "zod";

export const startupStatusSchema = z.discriminatedUnion("mode", [
  z
    .object({
      mode: z.literal("ready"),
      generationId: z.string().uuid(),
    })
    .strict(),
  z
    .object({
      mode: z.literal("recovery_required"),
      reason: z.string().min(1),
    })
    .strict(),
]);

export type StartupStatus = z.infer<typeof startupStatusSchema>;
