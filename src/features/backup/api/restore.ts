import { restoreResultSchema } from "../../../shared/contracts/restore";
import { invokeCommand } from "../../../shared/lib/invoke";

export const restoreBackup = (fileName: string) =>
  invokeCommand(
    "restore_backup",
    { fileName, dataLossAcknowledged: true },
    restoreResultSchema,
  );
