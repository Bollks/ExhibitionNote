import type { OcrRuntimeAvailability } from "./contracts";
import { PaddleClient } from "./paddleClient";

export const ocrRuntime: OcrRuntimeAvailability = {
  enabled: true,
  createClient: async () => new PaddleClient(),
};
