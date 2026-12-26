export type FindMatch = { line: number; start: number; end: number };

export const FIND_CAP = 10_000;
export const HIGHLIGHT_MAX_BYTES = 2_000_000;
export const HIGHLIGHT_MAX_LINES = 50_000;
export const LINE_MAX_CHARS = 10_000;

const literal = (text: string) => text.replace(/[.*+?^${}()|[\]\\]/g, "\\$&");

export function findAll(
  lines: string[],
  query: string,
  matchCase: boolean,
  cap: number,
): { matches: FindMatch[]; capped: boolean } {
  const matches: FindMatch[] = [];
  if (!query) return { matches, capped: false };
  // A pattern keeps offsets in the line's own units, which lower-casing the text would not.
  const pattern = new RegExp(literal(query), matchCase ? "g" : "gi");
  for (let line = 0; line < lines.length; line++) {
    for (const found of lines[line].matchAll(pattern)) {
      if (matches.length === cap) return { matches, capped: true };
      const start = found.index ?? 0;
      matches.push({ line, start, end: start + found[0].length });
    }
  }
  return { matches, capped: false };
}
