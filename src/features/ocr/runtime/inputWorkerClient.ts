import {
  validateEncodedImage,
  type SupportedImageMime,
} from "../model/inputValidation";
import type {
  InputWorkerRequest,
  InputWorkerResponse,
} from "./inputWorkerProtocol";

type WorkerLike = Pick<Worker, "postMessage" | "terminate"> & {
  onmessage: ((event: MessageEvent<InputWorkerResponse>) => void) | null;
};

type Pending = {
  resolve: (value: {
    image: ImageBitmap;
    width: number;
    height: number;
  }) => void;
  reject: (error: Error) => void;
};

export class BrowserInputWorkerClient {
  private readonly worker: WorkerLike;
  private pending: { requestId: string; promise: Pending } | null = null;

  constructor(
    worker: WorkerLike = new Worker(
      new URL("./input.worker.ts", import.meta.url),
      {
        type: "module",
      },
    ),
  ) {
    this.worker = worker;
    this.worker.onmessage = (event) => this.receive(event.data);
  }

  preprocess(
    bytes: ArrayBuffer,
    declaredMime: SupportedImageMime,
    requestId: string,
  ): Promise<{ image: ImageBitmap; width: number; height: number }> {
    validateEncodedImage(new Uint8Array(bytes), declaredMime);
    this.pending?.promise.reject(new Error("ocr_stale_result"));
    return new Promise((resolve, reject) => {
      this.pending = { requestId, promise: { resolve, reject } };
      const request: InputWorkerRequest = {
        kind: "preprocess",
        requestId,
        bytes,
        declaredMime,
      };
      this.worker.postMessage(request, [bytes]);
    });
  }

  dispose(): void {
    this.pending?.promise.reject(new Error("ocr_disposed"));
    this.pending = null;
    this.worker.terminate();
  }

  private receive(response: InputWorkerResponse): void {
    if (!this.pending || response.requestId !== this.pending.requestId) {
      if (response.kind === "success") response.image.close();
      return;
    }
    const pending = this.pending.promise;
    this.pending = null;
    if (response.kind === "error") {
      pending.reject(new Error(response.code));
    } else {
      pending.resolve({
        image: response.image,
        width: response.width,
        height: response.height,
      });
    }
  }
}
