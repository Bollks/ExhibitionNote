import {
  credentialStatusSchema,
  type CredentialStatus,
} from "../../../shared/contracts/credentials";
import { invokeCommand } from "../../../shared/lib/invoke";

export function getDeepSeekCredentialStatus(): Promise<CredentialStatus> {
  return invokeCommand(
    "get_deepseek_credential_status",
    undefined,
    credentialStatusSchema,
  );
}

export function setDeepSeekApiKey(apiKey: string): Promise<CredentialStatus> {
  return invokeCommand(
    "set_deepseek_api_key",
    { apiKey },
    credentialStatusSchema,
  );
}

export function clearDeepSeekApiKey(): Promise<CredentialStatus> {
  return invokeCommand(
    "clear_deepseek_api_key",
    undefined,
    credentialStatusSchema,
  );
}
