export const QUICK_OPEN_DELAY_MS = 80;

export function parse(text: string): { query: string; line: number | null; column: number | null } {
  const m = /^(.+?):(\d+)(?::(\d+))?$/.exec(text);
  if (!m) return { query: text, line: null, column: null };
  return { query: m[1], line: Number(m[2]), column: m[3] ? Number(m[3]) : null };
}

/** Code-unit indexes in `name` of `query`'s letters, in order, ignoring case; empty when they are not all there. */
export function marked(name: string, query: string): number[] {
  const out: number[] = [];
  let i = 0;
  for (const ch of query) {
    const want = ch.toLowerCase();
    for (;;) {
      if (i >= name.length) return [];
      const c = String.fromCodePoint(name.codePointAt(i) ?? 0);
      const at = i;
      i += c.length;
      if (c.toLowerCase() !== want) continue;
      out.push(at);
      if (c.length === 2) out.push(at + 1);
      break;
    }
  }
  return out;
}
