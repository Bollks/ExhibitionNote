import { describe, expect, it } from "vitest";
import {
  MAX_IMAGE_BYTES,
  planDecodedImage,
  validateEncodedImage,
} from "./inputValidation";

const png = new Uint8Array([0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a]);
const jpeg = new Uint8Array([0xff, 0xd8, 0xff, 0xe0]);
const webp = new Uint8Array([
  0x52, 0x49, 0x46, 0x46, 0, 0, 0, 0, 0x57, 0x45, 0x42, 0x50,
]);

describe("OCR image validation", () => {
  it.each([
    [png, "image/png"],
    [jpeg, "image/jpeg"],
    [webp, "image/webp"],
  ] as const)("accepts matching image magic", (bytes, mime) => {
    expect(() => validateEncodedImage(bytes, mime)).not.toThrow();
  });

  it("rejects MIME mismatch, corrupt data, and the byte limit plus one", () => {
    expect(() => validateEncodedImage(png, "image/jpeg")).toThrow(
      "ocr_mime_mismatch",
    );
    expect(() =>
      validateEncodedImage(new Uint8Array([1, 2, 3]), "image/png"),
    ).toThrow("ocr_invalid_image_magic");
    expect(() =>
      validateEncodedImage(new Uint8Array(MAX_IMAGE_BYTES + 1), "image/png"),
    ).toThrow("ocr_image_too_large");
  });

  it("accepts exact decoded limits and rejects side/pixel overflow", () => {
    expect(planDecodedImage(10_000, 4_000)).toMatchObject({
      targetWidth: 4_096,
      targetHeight: 1_638,
      resizeRequired: true,
    });
    expect(() => planDecodedImage(12_001, 1)).toThrow("ocr_side_too_large");
    expect(() => planDecodedImage(8_000, 5_001)).toThrow(
      "ocr_pixel_count_too_large",
    );
    expect(planDecodedImage(4_096, 4_096).resizeRequired).toBe(false);
    expect(planDecodedImage(4_097, 1).resizeRequired).toBe(true);
  });
});
