import { PaddleOCR } from "@paddleocr/paddleocr-js";
import detModelUrl from "../vendor/models/PP-OCRv6_small_det_onnx_infer.tar?url";
import recModelUrl from "../vendor/models/PP-OCRv6_small_rec_onnx_infer.tar?url";
import ortMjsUrl from "../vendor/ort/ort-wasm-simd-threaded.mjs?url";
import ortWasmUrl from "../vendor/ort/ort-wasm-simd-threaded.wasm?url";
import type {
  OcrClient,
  OcrProgress,
  OcrResult,
  OcrRuntimeAvailability,
} from "./contracts";

class LocalPaddleClient implements OcrClient {
  private engine: Awaited<ReturnType<typeof PaddleOCR.create>> | null = null;

  async initialize(): Promise<void> {
    if (this.engine) return;
    void ortWasmUrl;
    this.engine = await PaddleOCR.create({
      lang: "ch",
      ocrVersion: "PP-OCRv6",
      textDetectionModelName: "PP-OCRv6_small_det",
      textDetectionModelAsset: { url: detModelUrl },
      textRecognitionModelName: "PP-OCRv6_small_rec",
      textRecognitionModelAsset: { url: recModelUrl },
      worker: true,
      ortOptions: {
        backend: "wasm",
        wasmPaths: new URL(".", ortMjsUrl).href,
        numThreads: 1,
        simd: true,
      },
    });
  }

  async recognize(
    blob: Blob,
    requestId: string,
    onProgress: (progress: OcrProgress) => void,
  ): Promise<OcrResult> {
    onProgress({ requestId, phase: "initializing" });
    await this.initialize();
    onProgress({ requestId, phase: "recognizing" });
    const [result] = await this.engine!.predict(blob);
    if (!result) throw new Error("ocr_empty_result");
    const lines = result.items.map((item) => ({
      text: item.text,
      score: item.score,
      polygon: item.poly.map(
        (point) => [point[0], point[1]] as [number, number],
      ),
      lowConfidence: item.score < 0.75,
    }));
    return {
      text: lines.map((line) => line.text).join("\n"),
      lines,
      metrics: {
        detMs: result.metrics.detMs,
        recMs: result.metrics.recMs,
        totalMs: result.metrics.totalMs,
      },
    };
  }

  async dispose(): Promise<void> {
    await this.engine?.dispose();
    this.engine = null;
  }
}

export const ocrRuntime: OcrRuntimeAvailability = {
  enabled: true,
  createClient: async () => new LocalPaddleClient(),
};
