import { invoke } from "@tauri-apps/api/core";
import { z } from "zod";
import { commandErrorSchema, type CommandError } from "../contracts/command";

function unexpectedCommandError(): CommandError {
  return {
    code: "unexpected_command_error",
    message: "An unexpected command error occurred.",
    retryable: false,
    requestId: crypto.randomUUID(),
  };
}

export async function invokeCommand<T>(
  command: string,
  args: Record<string, unknown> | undefined,
  output: z.ZodType<T>,
): Promise<T> {
  try {
    return output.parse(await invoke(command, args));
  } catch (error) {
    const commandError = commandErrorSchema.safeParse(error);

    if (commandError.success) {
      throw commandError.data;
    }

    throw unexpectedCommandError();
  }
}
