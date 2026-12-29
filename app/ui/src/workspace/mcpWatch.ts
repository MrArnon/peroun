// The plugin servers each open session reports, and the marker's count of those with a problem.
import { type LiveMcp, mcpProblems } from "./mcpProblems";

const PROBLEM = new Set(["failed", "needs-auth"]);

let rows: ReadonlyMap<string, readonly LiveMcp[]> = new Map();
let count = 0;
const listeners = new Set<() => void>();

function put(key: string, next: readonly LiveMcp[] | null) {
  if (!next && !rows.has(key)) return;
  const map = new Map(rows);
  if (next)
    map.set(
      key,
      next.map(({ name, status }) => ({ name, status })),
    );
  else map.delete(key);
  rows = map;
  count = mcpProblems(rows);
  for (const cb of [...listeners]) cb();
}

export const setFromReady = (key: string, _cwd: string, servers: readonly LiveMcp[]) =>
  put(key, servers);
export const setFromStatus = (key: string, _cwd: string, servers: readonly LiveMcp[]) =>
  put(key, servers);
export const dropSession = (key: string) => put(key, null);
export const problemCount = () => count;

/** Each server with a problem, once, with the first status seen. */
export function problems(): LiveMcp[] {
  const seen = new Map<string, LiveMcp>();
  for (const list of rows.values())
    for (const r of list) if (PROBLEM.has(r.status) && !seen.has(r.name)) seen.set(r.name, r);
  return [...seen.values()];
}

// The workspace subscribes for its life; its sessions end with it.
export function subscribe(cb: () => void): () => void {
  listeners.add(cb);
  return () => {
    listeners.delete(cb);
    if (listeners.size === 0) for (const key of [...rows.keys()]) put(key, null);
  };
}
