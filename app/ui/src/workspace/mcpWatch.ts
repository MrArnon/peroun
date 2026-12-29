// The plugin servers each open session reports, and the problems the marker names.
import type { LiveMcp } from "./mcpProblems";

type Row = LiveMcp & { error?: string | null };
/** `at`: when the rows were written; `ready`: written by a ready frame. */
export type Entry = { cwd: string; rows: readonly Row[]; at: number; ready?: 1 };
export type ProblemServer = {
  name: string;
  status: "failed" | "needs-auth";
  sessions: { key: string; cwd: string; error: string | null }[];
};

let sessions: ReadonlyMap<string, Entry> = new Map();
let found: ProblemServer[] = [];
const listeners = new Set<() => void>();
/**
 * `mcp`: set by the marker's click, read and cleared by the view when it is shown; `ask`: the
 * asker's own listener, which keeps no session alive; `asking`: its chunk is loading or running.
 */
export const request: { mcp: boolean; ask?: () => void; asking?: boolean } = { mcp: false };

function put(key: string, next?: Entry) {
  if (!next && !sessions.has(key)) return;
  const map = new Map(sessions);
  if (next) map.set(key, next);
  else map.delete(key);
  sessions = map;
  const by = new Map<string, ProblemServer>();
  for (const [key, { cwd, rows }] of map)
    for (const { name, status, error } of rows)
      if (status === "failed" || status === "needs-auth") {
        const p = by.get(name) ?? { name, status, sessions: [] };
        if (status === "failed") p.status = status;
        by.set(name, p);
        p.sessions.push({ key, cwd, error: error ?? null });
      }
  found = [...by.values()];
  if (found.length && !request.asking) {
    request.asking = true;
    import("./mcpRecheck").then(
      (m) => m.startRecheck(),
      () => {
        request.asking = false;
      },
    );
  }
  for (const cb of [...listeners]) cb();
  request.ask?.();
}

export const setFromReady = (key: string, cwd: string, rows: readonly Row[]) => {
  const at = Date.now();
  if (at >= (sessions.get(key)?.at ?? 0)) put(key, { cwd, rows, at, ready: 1 });
};
// The panel's own write and the workspace's report of it carry the same answer.
export const setFromStatus = (key: string, cwd: string, rows: readonly Row[]) => {
  if (sessions.get(key)?.rows !== rows) put(key, { cwd, rows, at: Date.now() });
};
export const dropSession = (key: string) => put(key);
export const problemCount = () => found.length;
export const problems = () => found;
export const entries = () => sessions;

// The workspace subscribes for its life; its sessions end with it.
export function subscribe(cb: () => void): () => void {
  listeners.add(cb);
  return () => {
    listeners.delete(cb);
    if (!listeners.size) for (const key of [...sessions.keys()]) put(key);
  };
}
