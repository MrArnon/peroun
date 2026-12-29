import { SLASH_ROWS_MAX } from "../releaseLimits";

export function slashMatches<C extends { name: string; description?: string }>(
  commands: C[],
  query: string,
): { shown: C[]; more: number } {
  const q = query.toLowerCase();
  const words = q.match(/\S+/g);
  const rank = ({ name, description }: C) => {
    const n = name.replace(/^\//, "").toLowerCase();
    return n.startsWith(q)
      ? 0
      : n.split(/[:_/-]/).some((p) => p.startsWith(q))
        ? 1
        : n.includes(q)
          ? 2
          : words?.every((w) => description?.toLowerCase().includes(w))
            ? 3
            : 4;
  };
  const all = commands.filter((c) => rank(c) < 4).sort((a, b) => rank(a) - rank(b));
  const shown = all.slice(0, SLASH_ROWS_MAX);
  return { shown, more: all.length - shown.length };
}
