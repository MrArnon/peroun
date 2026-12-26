import type { StatusList, StatusMark } from "../api";

export type Side = "all" | "staged" | "unstaged";
export type SideRow = {
  path: string;
  oldPath: string | null;
  mark: StatusMark | "untracked" | "conflicted";
};

export function rowsFor(status: StatusList, side: "staged" | "unstaged"): SideRow[] {
  const rows: SideRow[] = [];
  for (const e of status.entries) {
    if (e.ignored) continue;
    const mark = e.conflicted
      ? "conflicted"
      : side === "staged"
        ? e.staged
        : (e.unstaged ?? (e.untracked ? "untracked" : null));
    if (mark) rows.push({ path: e.path, oldPath: mark === "renamed" ? e.oldPath : null, mark });
  }
  return rows.sort((a, b) => (a.path < b.path ? -1 : a.path > b.path ? 1 : 0));
}

export function countsOf(status: StatusList): { staged: number; unstaged: number } {
  return { staged: rowsFor(status, "staged").length, unstaged: rowsFor(status, "unstaged").length };
}

const DRIVE = /^[A-Za-z]:/;
const parts = (p: string) => p.replace(/\\/g, "/").split("/").filter(Boolean);

// Whether an absolute path lies inside the folder; drive paths compare without case.
export function insideFolder(path: string, cwd: string): boolean {
  const fold = DRIVE.test(cwd) ? (s: string) => s.toLowerCase() : (s: string) => s;
  const base = parts(cwd).map(fold);
  const own = parts(path).map(fold);
  return own.length > base.length && base.every((s, i) => s === own[i]);
}
