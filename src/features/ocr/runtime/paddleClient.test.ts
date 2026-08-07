import { expect, it, vi } from "vitest";
import { PaddleClient } from "./paddleClient";

it("reuses one engine, reports phases, and marks low-confidence text", async () => {
  const image = { close: vi.fn() } as unknown as ImageBitmap;
  const input = {
    preprocess: vi.fn().mockResolvedValue({ image, width: 100, height: 50 }),
    dispose: vi.fn(),
  };
  const engine = {
    predict: vi.fn().mockResolvedValue([
      {
        items: [
          { text: "清晰文字", score: 0.9, poly: [[0, 0]] },
          { text: "模糊文字", score: 0.7, poly: [[1, 1]] },
        ],
        metrics: { detMs: 1, recMs: 2, totalMs: 3 },
      },
    ]),
    dispose: vi.fn().mockResolvedValue(undefined),
  };
  const createEngine = vi.fn().mockResolvedValue(engine);
  const client = new PaddleClient(input as never, createEngine as never);
  const phases: string[] = [];
  const blob = new Blob(
    [new Uint8Array([0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a])],
    { type: "image/png" },
  );

  const first = await client.recognize(blob, "one", ({ phase }) =>
    phases.push(phase),
  );
  const second = await client.recognize(blob, "two", () => undefined);

  expect(phases).toEqual([
    "validating",
    "preprocessing",
    "initializing",
    "recognizing",
  ]);
  expect(first.text).toBe("清晰文字\n模糊文字");
  expect(first.lines[1]?.lowConfidence).toBe(true);
  expect(second.text).toBe(first.text);
  expect(createEngine).toHaveBeenCalledTimes(1);
  expect(image.close).toHaveBeenCalledTimes(2);
});
