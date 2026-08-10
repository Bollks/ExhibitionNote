import { invoke } from "@tauri-apps/api/core";
import { z } from "zod";

const imageDraftSchema = z.object({
  draftId: z.uuid(),
  mimeType: z.enum(["image/png", "image/jpeg", "image/webp"]),
  width: z.number().int().positive(),
  height: z.number().int().positive(),
  byteCount: z.number().int().nonnegative(),
});

const attachmentSchema = z.object({
  id: z.uuid(),
  exhibitionId: z.uuid(),
  mimeType: z.literal("image/webp"),
  width: z.number().int().positive(),
  height: z.number().int().positive(),
  fileSize: z.number().int().nonnegative(),
  sha256: z.string().regex(/^[a-f0-9]{64}$/),
});

export type ImageDraft = z.infer<typeof imageDraftSchema>;
export type ExhibitionAttachment = z.infer<typeof attachmentSchema>;

export async function stageSourceImage(file: File): Promise<ImageDraft> {
  const bytes = new Uint8Array(await file.arrayBuffer());
  return imageDraftSchema.parse(
    await invoke("stage_source_image", bytes, {
      headers: { "X-Declared-Mime": file.type },
    }),
  );
}

export function discardSourceImageDraft(draftId: string): Promise<void> {
  return invoke("discard_source_image_draft", { draftId });
}

export async function listExhibitionSourceImages(
  exhibitionId: string,
): Promise<ExhibitionAttachment[]> {
  return z
    .array(attachmentSchema)
    .parse(await invoke("list_exhibition_source_images", { exhibitionId }));
}

export async function readExhibitionAttachment(
  attachmentId: string,
): Promise<Uint8Array> {
  const value = await invoke<ArrayBuffer | Uint8Array>(
    "read_exhibition_attachment",
    { attachmentId },
  );
  return value instanceof Uint8Array ? value : new Uint8Array(value);
}
