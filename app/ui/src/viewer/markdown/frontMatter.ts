const FRONT = /^---[ \t]*\r?\n(?:([\s\S]*?)\r?\n)?---[ \t]*(?:\r?\n|$)/;

export function splitFrontMatter(text: string): { front: string | null; body: string } {
  const m = FRONT.exec(text);
  if (!m) return { front: null, body: text };
  return { front: m[1] ?? "", body: text.slice(m[0].length) };
}
