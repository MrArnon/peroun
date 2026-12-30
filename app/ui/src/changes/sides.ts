import type { StatusEntry, StatusList, StatusMark } from "../api";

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

// A conflict's "stage" marks it as resolved.
export type Act = "stage" | "unstage" | "discard";

export function entriesByPath(status: StatusList | null): Map<string, StatusEntry> {
  return new Map(status?.repo ? status.entries.map((e) => [e.path, e]) : []);
}

export function actsFor(entry: StatusEntry | undefined, side: Side): Act[] {
  if (!entry || entry.ignored) return [];
  if (entry.conflicted) return ["stage"];
  const work = entry.unstaged !== null || entry.untracked;
  const acts: Act[] = [];
  if (work && side !== "staged") acts.push("stage");
  if (entry.staged && side !== "unstaged") acts.push("unstage");
  if (work && side !== "staged") acts.push("discard");
  return acts;
}

// The paths a list's "Stage all", "Unstage all" or "Discard all" sends; conflicts stay one by one.
export function listPaths(
  paths: string[],
  entries: Map<string, StatusEntry>,
  side: Side,
): Record<Act, string[]> {
  const out: Record<Act, string[]> = { stage: [], unstage: [], discard: [] };
  for (const path of paths) {
    const entry = entries.get(path);
    if (entry?.conflicted) continue;
    for (const act of actsFor(entry, side)) out[act].push(path);
  }
  return out;
}

// Whether a dirty editor's absolute path is this folder's relative path; drives fold case.
export function samePath(abs: string, cwd: string, rel: string): boolean {
  const fold = DRIVE.test(cwd) ? (s: string) => s.toLowerCase() : (s: string) => s;
  const a = parts(abs).map(fold);
  const b = [...parts(cwd), ...parts(rel)].map(fold);
  return a.length === b.length && a.every((s, i) => s === b[i]);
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
