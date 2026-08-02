import {
  appSettingsSchema,
  type AppSettings,
  type UpdateAppSettingsRequest,
} from "../../../shared/contracts/settings";
import { invokeCommand } from "../../../shared/lib/invoke";

export function getAppSettings(): Promise<AppSettings> {
  return invokeCommand("get_app_settings", undefined, appSettingsSchema);
}

export function updateAppSettings(
  request: UpdateAppSettingsRequest,
): Promise<AppSettings> {
  return invokeCommand("update_app_settings", { request }, appSettingsSchema);
}
