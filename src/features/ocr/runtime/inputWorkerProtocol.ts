import type { SupportedImageMime } from "../model/inputValidation";

export type InputWorkerRequest = {
  kind: "preprocess";
  requestId: string;
  bytes: ArrayBuffer;
  declaredMime: SupportedImageMime;
};

export type InputWorkerResponse =
  | {
      kind: "success";
      requestId: string;
      image: ImageBitmap;
      width: number;
      height: number;
    }
  | { kind: "error"; requestId: string; code: string };
