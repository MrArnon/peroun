export const FRAME_CSP =
  "default-src 'none'; img-src data:; style-src 'unsafe-inline'; font-src data:";

const META = `<meta http-equiv="Content-Security-Policy" content="${FRAME_CSP}">`;

const LEAD = String.raw`(?:\s+|<!--[\s\S]*?-->)*`;
const DOCTYPE = String.raw`<!doctype\b[^>]*>`;
const BEFORE_HEAD = new RegExp(
  String.raw`^(?:\s+|<!--[\s\S]*?-->|${DOCTYPE}|<html\b[^>]*>)*<head\b[^>]*>`,
  "i",
);
const LEADING_DOCTYPE = new RegExp(`^${LEAD}${DOCTYPE}`, "i");

// The meta must be the first element the parser sees, or earlier elements could load first.
export function withCsp(html: string): string {
  const at = (BEFORE_HEAD.exec(html) ?? LEADING_DOCTYPE.exec(html))?.[0].length ?? 0;
  return html.slice(0, at) + META + html.slice(at);
}
