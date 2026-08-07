export type OcrProgressPhase =
  "validating" | "preprocessing" | "initializing" | "recognizing";

export type OcrProgress = { requestId: string; phase: OcrProgressPhase };

export type OcrLine = {
  text: string;
  score: number;
  polygon: Array<[number, number]>;
  lowConfidence: boolean;
};

export type OcrResult = {
  text: string;
  lines: OcrLine[];
  metrics: { detMs: number; recMs: number; totalMs: number };
};

export interface OcrClient {
  initialize(): Promise<void>;
  recognize(
    blob: Blob,
    requestId: string,
    onProgress: (progress: OcrProgress) => void,
  ): Promise<OcrResult>;
  dispose(): Promise<void>;
}

export type OcrRuntimeAvailability =
  | { enabled: false; reason: "not_in_build" | "release_gate_closed" }
  | { enabled: true; createClient: () => Promise<OcrClient> };
