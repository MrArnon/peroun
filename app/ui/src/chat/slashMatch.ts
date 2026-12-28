import { SLASH_ROWS_MAX } from "../releaseLimits";

export function slashMatches<C extends { name: string }>(
  commands: C[],
  query: string,
): { shown: C[]; more: number } {
  const q = query.toLowerCase();
  const rank = ({ name }: C) => {
    const n = name.replace(/^\//, "").toLowerCase();
    return n.startsWith(q)
      ? 0
      : n.split(/[:_/-]/).some((p) => p.startsWith(q))
        ? 1
        : n.includes(q)
          ? 2
          : 3;
  };
  const all = commands.filter((c) => rank(c) < 3).sort((a, b) => rank(a) - rank(b));
  const shown = all.slice(0, SLASH_ROWS_MAX);
  return { shown, more: all.length - shown.length };
}
