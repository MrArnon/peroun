const ESC = 0x1b;
const ELLIPSIS = "…";

const inRange = (c: number, lo: number, hi: number) => c >= lo && c <= hi;

const isInvisibleFormat = (c: number) =>
  inRange(c, 0x200b, 0x200f) ||
  inRange(c, 0x202a, 0x202e) ||
  inRange(c, 0x2060, 0x2064) ||
  inRange(c, 0x2066, 0x2069) ||
  c === 0xfeff;

const isDropped = (c: number) =>
  c < 0x20 || inRange(c, 0x7f, 0x9f) || c === 0x61c || isInvisibleFormat(c);

function skipEscape(points: number[], at: number): number {
  const next = points[at];
  if (next === 0x5b) {
    let i = at + 1;
    while (i < points.length && inRange(points[i] as number, 0x20, 0x3f)) i++;
    if (i < points.length && inRange(points[i] as number, 0x40, 0x7e)) i++;
    return i;
  }
  if (next === 0x5d) {
    let i = at + 1;
    while (i < points.length) {
      const c = points[i++] as number;
      if (c === 0x07) break;
      if (c === ESC) {
        if (points[i] === 0x5c) i++;
        break;
      }
    }
    return i;
  }
  let i = at;
  while (i < points.length && inRange(points[i] as number, 0x20, 0x2f)) i++;
  if (i < points.length && inRange(points[i] as number, 0x30, 0x7e)) i++;
  return i;
}

function strip(s: string): string {
  const points = Array.from(s, (ch) => ch.codePointAt(0) ?? 0);
  let out = "";
  let i = 0;
  while (i < points.length) {
    const c = points[i++] as number;
    if (c === ESC) {
      i = skipEscape(points, i);
    } else if (c === 0x0a || c === 0x09 || !isDropped(c)) {
      out += String.fromCodePoint(c);
    }
  }
  return out;
}

function cut(s: string, maxBytes: number): string {
  if (Buffer.byteLength(s, "utf8") <= maxBytes) return s;
  let bytes = 0;
  let out = "";
  for (const ch of s) {
    const n = Buffer.byteLength(ch, "utf8");
    if (bytes + n > maxBytes) break;
    bytes += n;
    out += ch;
  }
  return out + ELLIPSIS;
}

/** Whether `s` holds a control or invisible formatting character. */
export function hasHidden(s: string): boolean {
  for (const ch of s) if (isDropped(ch.codePointAt(0) ?? 0)) return true;
  return false;
}

/** Plain, inert, one-line text: escapes, controls and invisible formatting removed,
 *  whitespace runs made one space, trimmed, and cut to `maxBytes` with an ellipsis. */
export function cleanLine(s: string, maxBytes: number): string {
  const words = strip(s)
    .split(/\s+/u)
    .filter((w) => w !== "");
  return cut(words.join(" "), maxBytes);
}
