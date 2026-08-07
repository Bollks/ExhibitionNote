import { planDecodedImage } from "../model/inputValidation";
import type {
  InputWorkerRequest,
  InputWorkerResponse,
} from "./inputWorkerProtocol";

type WorkerScope = {
  onmessage: ((event: MessageEvent<InputWorkerRequest>) => void) | null;
  postMessage(message: InputWorkerResponse, transfer?: Transferable[]): void;
};

const scope = globalThis as unknown as WorkerScope;

scope.onmessage = (event) => {
  const request = event.data;
  void preprocess(request)
    .then((response) => scope.postMessage(response, [response.image]))
    .catch((error: unknown) => {
      scope.postMessage({
        kind: "error",
        requestId: request.requestId,
        code: error instanceof Error ? error.message : "ocr_preprocess_failed",
      });
    });
};

async function preprocess(
  request: InputWorkerRequest,
): Promise<Extract<InputWorkerResponse, { kind: "success" }>> {
  if (
    typeof createImageBitmap !== "function" ||
    typeof OffscreenCanvas === "undefined"
  ) {
    throw new Error("ocr_environment_unsupported");
  }
  const source = await createImageBitmap(
    new Blob([request.bytes], { type: request.declaredMime }),
  );
  const plan = planDecodedImage(source.width, source.height);
  if (!plan.resizeRequired) {
    return {
      kind: "success",
      requestId: request.requestId,
      image: source,
      width: plan.width,
      height: plan.height,
    };
  }
  const canvas = new OffscreenCanvas(plan.targetWidth, plan.targetHeight);
  const context = canvas.getContext("2d");
  if (!context) {
    source.close();
    throw new Error("ocr_environment_unsupported");
  }
  context.drawImage(source, 0, 0, plan.targetWidth, plan.targetHeight);
  source.close();
  return {
    kind: "success",
    requestId: request.requestId,
    image: canvas.transferToImageBitmap(),
    width: plan.width,
    height: plan.height,
  };
}
