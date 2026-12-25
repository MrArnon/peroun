import { IMAGE_MEDIA_TYPES, type ImageMediaType, type PromptImage } from "../protocol.js";

export const MAX_PROMPT_IMAGES = 10;
export const MAX_IMAGE_DATA_CHARS = 7_000_000;

const MESSAGE_ID = /^[0-9a-f]{8}-[0-9a-f]{4}-4[0-9a-f]{3}-[89ab][0-9a-f]{3}-[0-9a-f]{12}$/;
const BASE64 = /^[A-Za-z0-9+/]*={0,2}$/;

export function isMessageId(v: unknown): v is string {
  return typeof v === "string" && MESSAGE_ID.test(v);
}

const isBase64 = (v: unknown): v is string =>
  typeof v === "string" &&
  v.length > 0 &&
  v.length <= MAX_IMAGE_DATA_CHARS &&
  v.length % 4 === 0 &&
  BASE64.test(v);

export function parseImages(v: unknown): PromptImage[] {
  if (!Array.isArray(v) || v.length > MAX_PROMPT_IMAGES) throw new Error("images are not valid");
  return v.map((item: unknown) => {
    if (typeof item !== "object" || item === null || Array.isArray(item)) {
      throw new Error("images are not valid");
    }
    const { mediaType, data } = item as Record<string, unknown>;
    if (!IMAGE_MEDIA_TYPES.includes(mediaType as ImageMediaType) || !isBase64(data)) {
      throw new Error("images are not valid");
    }
    return { mediaType: mediaType as ImageMediaType, data };
  });
}

export function userContent(text: string, images: PromptImage[]): string | unknown[] {
  if (images.length === 0) return text;
  const blocks: unknown[] = images.map((i) => ({
    type: "image",
    source: { type: "base64", media_type: i.mediaType, data: i.data },
  }));
  if (text !== "") blocks.push({ type: "text", text });
  return blocks;
}
