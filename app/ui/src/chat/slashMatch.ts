import { SLASH_ROWS_MAX } from "../releaseLimits";

export function slashMatches<C extends { name: string; description?: string }>(
  commands: C[],
  query: string,
): { shown: C[]; more: number } {
  const q = query.toLowerCase();
  const words = q.split(/\s+/).filter(Boolean);
  const rank = ({ name, description }: C) => {
    const n = name.replace(/^\//, "").toLowerCase();
    const d = description?.toLowerCase() ?? "";
    return n.startsWith(q)
      ? 0
      : n.split(/[:_/-]/).some((p) => p.startsWith(q))
        ? 1
        : n.includes(q)
          ? 2
          : words.length > 0 && words.every((w) => d.includes(w))
            ? 3
            : 4;
  };
  const all = commands.filter((c) => rank(c) < 4).sort((a, b) => rank(a) - rank(b));
  const shown = all.slice(0, SLASH_ROWS_MAX);
  return { shown, more: all.length - shown.length };
}
