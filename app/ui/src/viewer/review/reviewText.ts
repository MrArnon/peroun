import { mentionText } from "../../chat/mentions/mentionToken";
import { QUOTED_LINE_MAX, QUOTED_LINES_MAX } from "./limits";
import type { ReviewComment } from "./store";

const REMOVED = " (removed lines, as in the last commit)";

/** The path from `cwd`, or the path itself when it is outside it. */
export function relativeTo(path: string, cwd: string | null): string {
  if (cwd == null) return path;
  const base = cwd.replace(/[\\/]+$/, "");
  const rest = path.slice(base.length);
  return path.startsWith(base) && /^[\\/]/.test(rest) ? rest.slice(1).replaceAll("\\", "/") : path;
}

function cut(line: string): string {
  if (line.length <= QUOTED_LINE_MAX) return line;
  // Never split a surrogate pair.
  const end = /[\uD800-\uDBFF]/.test(line[QUOTED_LINE_MAX - 1])
    ? QUOTED_LINE_MAX - 1
    : QUOTED_LINE_MAX;
  return `${line.slice(0, end)}…`;
}

export function reviewText(path: string, cwd: string | null, comments: ReviewComment[]): string {
  const rel = relativeTo(path, cwd);
  const mention = mentionText({ path: rel, kind: "file" });
  const out = [`Review of ${rel}:`];
  for (const c of [...comments].sort((a, b) => a.from - b.from || a.to - b.to)) {
    const range = c.from === c.to ? `#L${c.from}` : `#L${c.from}-${c.to}`;
    out.push("", `${mention}${range}${c.side === "old" ? REMOVED : ""}`);
    for (const q of c.quoted.slice(0, QUOTED_LINES_MAX)) out.push(`> ${cut(q)}`);
    if (c.quoted.length > QUOTED_LINES_MAX) out.push("> …");
    out.push(c.text);
  }
  return out.join("\n");
}
