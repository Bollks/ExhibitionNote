import {
  startupStatusSchema,
  type StartupStatus,
} from "../../../shared/contracts/startup";
import { invokeCommand } from "../../../shared/lib/invoke";

export function getStartupStatus(): Promise<StartupStatus> {
  return invokeCommand("get_startup_status", undefined, startupStatusSchema);
}
