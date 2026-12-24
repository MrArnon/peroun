export const PREVIEW_CHARS = 120;

const collapse = (text: string) => text.replace(/\s+/g, " ").trim();

export function thinkingPreview(text: string): string {
  // Only the end shows, so a long thought is not rescanned whole on every delta.
  const tail = text.length > 4 * PREVIEW_CHARS ? collapse(text.slice(-4 * PREVIEW_CHARS)) : "";
  const line = tail.length > PREVIEW_CHARS ? tail : collapse(text);
  return line.length > PREVIEW_CHARS ? `…${line.slice(-PREVIEW_CHARS)}` : line;
}
