import { z } from "zod";

export const appInfoSchema = z
  .object({
    appVersion: z.string(),
    platform: z.literal("windows"),
  })
  .strict();

export type AppInfo = z.infer<typeof appInfoSchema>;
