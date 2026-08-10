export type SupportedImageMime = "image/png" | "image/jpeg" | "image/webp";

export const MAX_IMAGE_BYTES = 25 * 1024 * 1024;
export const MAX_IMAGE_SIDE = 12_000;
export const MAX_IMAGE_PIXELS = 40_000_000;
export const MAX_OCR_WORK_SIDE = 4_096;

const signatures: Record<SupportedImageMime, (bytes: Uint8Array) => boolean> = {
  "image/png": (bytes) =>
    bytes.length >= 8 &&
    [0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a].every(
      (value, index) => bytes[index] === value,
    ),
  "image/jpeg": (bytes) =>
    bytes.length >= 3 &&
    bytes[0] === 0xff &&
    bytes[1] === 0xd8 &&
    bytes[2] === 0xff,
  "image/webp": (bytes) =>
    bytes.length >= 12 &&
    String.fromCharCode(...bytes.slice(0, 4)) === "RIFF" &&
    String.fromCharCode(...bytes.slice(8, 12)) === "WEBP",
};

export function isSupportedImageMime(
  value: string,
): value is SupportedImageMime {
  return (
    value === "image/png" || value === "image/jpeg" || value === "image/webp"
  );
}

export function validateEncodedImage(
  bytes: Uint8Array,
  declaredMime: SupportedImageMime,
): void {
  if (bytes.byteLength > MAX_IMAGE_BYTES)
    throw new Error("ocr_image_too_large");
  const detected = (
    Object.entries(signatures) as Array<
      [SupportedImageMime, (value: Uint8Array) => boolean]
    >
  ).find(([, matches]) => matches(bytes))?.[0];
  if (!detected) throw new Error("ocr_invalid_image_magic");
  if (detected !== declaredMime) throw new Error("ocr_mime_mismatch");
}

export type DecodedImagePlan = {
  width: number;
  height: number;
  targetWidth: number;
  targetHeight: number;
  resizeRequired: boolean;
};

export function planDecodedImage(
  width: number,
  height: number,
): DecodedImagePlan {
  if (
    !Number.isInteger(width) ||
    !Number.isInteger(height) ||
    width <= 0 ||
    height <= 0
  ) {
    throw new Error("ocr_invalid_dimensions");
  }
  if (width > MAX_IMAGE_SIDE || height > MAX_IMAGE_SIDE) {
    throw new Error("ocr_side_too_large");
  }
  if (width * height > MAX_IMAGE_PIXELS) {
    throw new Error("ocr_pixel_count_too_large");
  }
  const longest = Math.max(width, height);
  if (longest <= MAX_OCR_WORK_SIDE) {
    return {
      width,
      height,
      targetWidth: width,
      targetHeight: height,
      resizeRequired: false,
    };
  }
  const scale = MAX_OCR_WORK_SIDE / longest;
  return {
    width,
    height,
    targetWidth: Math.max(1, Math.round(width * scale)),
    targetHeight: Math.max(1, Math.round(height * scale)),
    resizeRequired: true,
  };
}
