import type { FolderState, SessionRow } from "./api";
import { withMarks } from "./changes/visible";

export type Group = { key: string; label: string; sessions: SessionRow[] };

// The key stays the 0.4.0 label so stored hidden, collapsed and expanded lists still match.
export const NO_FOLDER = "(no folder)";
export const OTHER_SESSIONS = "Other sessions";
// Once the folders' states are known the group also holds the sessions of other folders.
export const OTHER_FOLDERS = "Other folders";
// A slash never appears in a folder's last segment, so this key cannot meet a repository's.
export const PINNED = "/pinned";

export function repoLabel(cwd: string | null): string {
  if (!cwd) return NO_FOLDER;
  const parts = cwd.split(/[\\/]/).filter((p) => p.length > 0);
  return parts[parts.length - 1] ?? NO_FOLDER;
}

export function groupLabel(key: string): string {
  return key === NO_FOLDER ? OTHER_SESSIONS : key;
}

// The folder the session started in; its latest one moves with every `cd`.
export const folderOf = (s: SessionRow) => s.projectCwd ?? s.cwd;

const time = (s: SessionRow) => s.updatedMs ?? 0;

// Until the folders' states are known, every folder keeps a group of its own.
export function groupSessions(
  rows: SessionRow[],
  pinned?: ReadonlySet<string>,
  states?: ReadonlyMap<string, FolderState>,
): Group[] {
  const byKey = new Map<string, SessionRow[]>();
  for (const row of rows) {
    const folder = folderOf(row);
    const key = pinned?.has(row.id)
      ? PINNED
      : states && states.get(folder ?? "") !== "known"
        ? NO_FOLDER
        : repoLabel(folder);
    byKey.set(key, [...(byKey.get(key) ?? []), row]);
  }
  const groups = [...byKey].map(([key, sessions]) => ({
    key,
    label:
      key === PINNED
        ? "Pinned"
        : withMarks(key === NO_FOLDER && states ? OTHER_FOLDERS : groupLabel(key)),
    sessions: [...sessions].sort((a, b) => time(b) - time(a)),
  }));
  return groups.sort(
    (a, b) =>
      Number(b.key === PINNED) - Number(a.key === PINNED) ||
      Number(a.key === NO_FOLDER) - Number(b.key === NO_FOLDER) ||
      time(b.sessions[0]) - time(a.sessions[0]),
  );
}

export function listedSessions(rows: SessionRow[]): SessionRow[] {
  return rows.filter((r) => r.userMessages > 0);
}
