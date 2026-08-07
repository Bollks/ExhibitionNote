import { z } from "zod";
import { backupSummarySchema } from "../../../shared/contracts/backup";
import { invokeCommand } from "../../../shared/lib/invoke";

export const createManualBackup = () =>
  invokeCommand("create_manual_backup", undefined, backupSummarySchema);
export const listBackups = () =>
  invokeCommand("list_backups", undefined, z.array(backupSummarySchema));
export const verifyBackup = (fileName: string) =>
  invokeCommand("verify_backup", { fileName }, backupSummarySchema);
export const deleteBackup = (fileName: string) =>
  invokeCommand("delete_backup", { fileName }, z.undefined());
export const openDataDirectory = () =>
  invokeCommand("open_data_directory", undefined, z.undefined());
export const openBackupDirectory = () =>
  invokeCommand("open_backup_directory", undefined, z.undefined());
