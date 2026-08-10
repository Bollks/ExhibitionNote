import { beforeEach, expect, it } from "vitest";
import { invokeMock } from "../../../test/tauri";
import {
  discardSourceImageDraft,
  readExhibitionAttachment,
  stageSourceImage,
} from "./imageDrafts";

beforeEach(() => invokeMock.mockReset());

it("stages bytes through raw IPC with the declared MIME header", async () => {
  invokeMock.mockResolvedValue({
    draftId: "018f89f0-8904-7cc5-b824-2f540120f25f",
    mimeType: "image/png",
    width: 10,
    height: 20,
    byteCount: 3,
  });
  const file = new File([new Uint8Array([1, 2, 3])], "poster.png", {
    type: "image/png",
  });
  const draft = await stageSourceImage(file);
  expect(draft.width).toBe(10);
  expect(invokeMock).toHaveBeenCalledWith(
    "stage_source_image",
    expect.any(Uint8Array),
    { headers: { "X-Declared-Mime": "image/png" } },
  );
});

it("discards by opaque UUID and accepts a raw attachment response", async () => {
  invokeMock.mockResolvedValueOnce(undefined);
  await discardSourceImageDraft("018f89f0-8904-7cc5-b824-2f540120f25f");
  expect(invokeMock).toHaveBeenCalledWith("discard_source_image_draft", {
    draftId: "018f89f0-8904-7cc5-b824-2f540120f25f",
  });
  invokeMock.mockResolvedValueOnce(new Uint8Array([82, 73, 70, 70]).buffer);
  await expect(
    readExhibitionAttachment("018f89f0-8904-7cc5-b824-2f540120f260"),
  ).resolves.toEqual(new Uint8Array([82, 73, 70, 70]));
});
