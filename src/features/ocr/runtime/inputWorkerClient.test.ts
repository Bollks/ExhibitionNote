import { expect, it, vi } from "vitest";
import { BrowserInputWorkerClient } from "./inputWorkerClient";
import type { InputWorkerResponse } from "./inputWorkerProtocol";

class FakeWorker {
  onmessage: ((event: MessageEvent<InputWorkerResponse>) => void) | null = null;
  postMessage = vi.fn();
  terminate = vi.fn();
  respond(value: InputWorkerResponse) {
    this.onmessage?.({ data: value } as MessageEvent<InputWorkerResponse>);
  }
}

function pngBuffer(): ArrayBuffer {
  return new Uint8Array([0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a])
    .buffer;
}

it("transfers the original buffer and resolves the matching response", async () => {
  const worker = new FakeWorker();
  const client = new BrowserInputWorkerClient(worker);
  const bytes = pngBuffer();
  const promise = client.preprocess(bytes, "image/png", "request-1");
  expect(worker.postMessage).toHaveBeenCalledWith(
    expect.objectContaining({ requestId: "request-1", bytes }),
    [bytes],
  );
  const image = { close: vi.fn() } as unknown as ImageBitmap;
  worker.respond({
    kind: "success",
    requestId: "request-1",
    image,
    width: 100,
    height: 50,
  });
  await expect(promise).resolves.toEqual({ image, width: 100, height: 50 });
});

it("rejects an older request and ignores its stale result", async () => {
  const worker = new FakeWorker();
  const client = new BrowserInputWorkerClient(worker);
  const first = client.preprocess(pngBuffer(), "image/png", "request-1");
  const second = client.preprocess(pngBuffer(), "image/png", "request-2");
  await expect(first).rejects.toThrow("ocr_stale_result");
  const staleImage = { close: vi.fn() } as unknown as ImageBitmap;
  worker.respond({
    kind: "success",
    requestId: "request-1",
    image: staleImage,
    width: 1,
    height: 1,
  });
  expect(staleImage.close).toHaveBeenCalled();
  worker.respond({
    kind: "error",
    requestId: "request-2",
    code: "decode_failed",
  });
  await expect(second).rejects.toThrow("decode_failed");
});
