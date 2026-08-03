import { z } from "zod";

export const credentialStatusSchema = z
  .object({ configured: z.boolean() })
  .strict();

export type CredentialStatus = z.infer<typeof credentialStatusSchema>;
