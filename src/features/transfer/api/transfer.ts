import { z } from "zod";
import {
  exportResultSchema,
  importCommitResultSchema,
  importSessionSchema,
  type ConflictAction,
  type ImportKind,
} from "../../../shared/contracts/transfer";
import { invokeCommand } from "../../../shared/lib/invoke";

export const exportJson = () =>
  invokeCommand("export_json", undefined, exportResultSchema.nullable());
export const exportCsv = () =>
  invokeCommand("export_csv", undefined, exportResultSchema.nullable());
export const previewImport = (kind: ImportKind) =>
  invokeCommand("preview_import", { kind }, importSessionSchema.nullable());
export const commitImport = (
  sessionId: string,
  conflictAction: ConflictAction,
) =>
  invokeCommand(
    "commit_import",
    { sessionId, conflictAction },
    importCommitResultSchema,
  );
export const cancelImport = (sessionId: string) =>
  invokeCommand("cancel_import", { sessionId }, z.undefined());
