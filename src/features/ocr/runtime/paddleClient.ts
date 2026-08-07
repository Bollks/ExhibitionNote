import { PaddleOCR } from "@paddleocr/paddleocr-js";
import detModelUrl from "../vendor/models/PP-OCRv6_small_det_onnx_infer.tar?url";
import recModelUrl from "../vendor/models/PP-OCRv6_small_rec_onnx_infer.tar?url";
import ortMjsUrl from "../vendor/ort/ort-wasm-simd-threaded.mjs?url";
import ortWasmUrl from "../vendor/ort/ort-wasm-simd-threaded.wasm?url";
import {
  isSupportedImageMime,
  type SupportedImageMime,
} from "../model/inputValidation";
import type { OcrClient, OcrProgress, OcrResult } from "./contracts";
import { BrowserInputWorkerClient } from "./inputWorkerClient";

type PaddleEngine = Awaited<ReturnType<typeof PaddleOCR.create>>;
type InputClient = Pick<BrowserInputWorkerClient, "preprocess" | "dispose">;

function createEngine(): Promise<PaddleEngine> {
  void ortWasmUrl;
  return PaddleOCR.create({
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

export class PaddleClient implements OcrClient {
  private enginePromise: Promise<PaddleEngine> | null = null;
  private activeRequestId: string | null = null;

  constructor(
    private readonly input: InputClient = new BrowserInputWorkerClient(),
    private readonly engineFactory: () => Promise<PaddleEngine> = createEngine,
  ) {}

  async initialize(): Promise<void> {
    this.enginePromise ??= this.engineFactory();
    await this.enginePromise;
  }

  async recognize(
    blob: Blob,
    requestId: string,
    onProgress: (progress: OcrProgress) => void,
  ): Promise<OcrResult> {
    if (!isSupportedImageMime(blob.type))
      throw new Error("ocr_unsupported_mime");
    this.activeRequestId = requestId;
    onProgress({ requestId, phase: "validating" });
    const bytes = await blob.arrayBuffer();
    this.ensureCurrent(requestId);
    onProgress({ requestId, phase: "preprocessing" });
    const prepared = await this.input.preprocess(
      bytes,
      blob.type as SupportedImageMime,
      requestId,
    );
    try {
      this.ensureCurrent(requestId);
      onProgress({ requestId, phase: "initializing" });
      await this.initialize();
      this.ensureCurrent(requestId);
      onProgress({ requestId, phase: "recognizing" });
      const [result] = await (
        await this.enginePromise!
      ).predict(prepared.image);
      this.ensureCurrent(requestId);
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
    } finally {
      prepared.image.close();
    }
  }

  async dispose(): Promise<void> {
    this.activeRequestId = null;
    this.input.dispose();
    if (this.enginePromise) await (await this.enginePromise).dispose();
    this.enginePromise = null;
  }

  private ensureCurrent(requestId: string): void {
    if (this.activeRequestId !== requestId) throw new Error("ocr_stale_result");
  }
}
