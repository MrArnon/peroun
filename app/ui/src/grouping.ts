import type { SessionRow } from "./api";

export type Group = { label: string; sessions: SessionRow[] };

export const NO_FOLDER = "(no folder)";

export function repoLabel(cwd: string | null): string {
  if (!cwd) return NO_FOLDER;
  const parts = cwd.split(/[\\/]/).filter((p) => p.length > 0);
  return parts[parts.length - 1] ?? NO_FOLDER;
}

const time = (s: SessionRow) => s.updatedMs ?? 0;

export function groupSessions(rows: SessionRow[]): Group[] {
  const byLabel = new Map<string, SessionRow[]>();
  for (const row of rows) {
    const label = repoLabel(row.cwd);
    byLabel.set(label, [...(byLabel.get(label) ?? []), row]);
  }
  const groups = [...byLabel].map(([label, sessions]) => ({
    label,
    sessions: [...sessions].sort((a, b) => time(b) - time(a)),
  }));
  return groups.sort((a, b) => time(b.sessions[0]) - time(a.sessions[0]));
}
