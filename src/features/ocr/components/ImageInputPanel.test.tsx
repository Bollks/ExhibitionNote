import { render, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { useState } from "react";
import { beforeEach, expect, it, vi } from "vitest";
import type { OcrClient } from "../runtime/contracts";
import { ImageInputPanel } from "./ImageInputPanel";
import { invokeMock } from "../../../test/tauri";

const recognize = vi.fn<OcrClient["recognize"]>();
const dispose = vi.fn<OcrClient["dispose"]>();

beforeEach(() => {
  vi.restoreAllMocks();
  recognize
    .mockReset()
    .mockImplementation(async (_blob, requestId, onProgress) => {
      onProgress({ requestId, phase: "recognizing" });
      return {
        text: "展览名称\n8月9日",
        lines: [
          { text: "展览名称", score: 0.99, polygon: [], lowConfidence: false },
          { text: "8月9日", score: 0.7, polygon: [], lowConfidence: true },
        ],
        metrics: { detMs: 1, recMs: 2, totalMs: 3 },
      };
    });
  dispose.mockReset().mockResolvedValue(undefined);
  vi.spyOn(URL, "createObjectURL").mockReturnValue("blob:preview");
  vi.spyOn(URL, "revokeObjectURL").mockImplementation(() => undefined);
  invokeMock.mockReset().mockResolvedValue({
    draftId: "018f89f0-8904-7cc5-b824-2f540120f25f",
    mimeType: "image/png",
    width: 1,
    height: 1,
    byteCount: 8,
  });
});

it("recognizes a local image and exposes only editable combined text", async () => {
  const user = userEvent.setup();
  function Harness() {
    const [text, setText] = useState("");
    return (
      <ImageInputPanel
        runtime={{
          enabled: true,
          createClient: async () => ({
            initialize: async () => {},
            recognize,
            dispose,
          }),
        }}
        text={text}
        onTextChange={setText}
      />
    );
  }
  render(<Harness />);
  const file = new File(
    [new Uint8Array([0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a])],
    "poster.png",
    { type: "image/png" },
  );
  await user.upload(screen.getByLabelText("选择图片"), file);
  await waitFor(() =>
    expect(screen.getByLabelText("OCR 文字")).toHaveValue("展览名称\n8月9日"),
  );
  expect(screen.getByText("低置信度")).toBeVisible();
  expect(recognize).toHaveBeenCalledWith(
    file,
    expect.any(String),
    expect.any(Function),
  );
  await user.clear(screen.getByLabelText("OCR 文字"));
  await user.type(screen.getByLabelText("OCR 文字"), "用户修正文字");
  expect(screen.getByLabelText("OCR 文字")).toHaveValue("用户修正文字");
});
