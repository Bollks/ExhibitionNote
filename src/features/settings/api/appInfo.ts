import { appInfoSchema, type AppInfo } from "../../../shared/contracts/app";
import { invokeCommand } from "../../../shared/lib/invoke";

export function getAppInfo(): Promise<AppInfo> {
  return invokeCommand("get_app_info", undefined, appInfoSchema);
}
