// Asks again for the plugin servers that still have a problem; loaded with the first one, it idles
// once none remains.
import { agentList } from "../api";
import { agentMcpReconnect, agentMcpStatus } from "../extensions/api";
import { dropSession, type Entry, entries, problems, request, setFromStatus } from "./mcpWatch";

export const MCP_RECHECK_MS = 30_000;
export const MCP_READY_RECHECK_MS = 3_000;
export const MCP_RECHECK_SESSIONS = 8;
// A needs-sign-in server is also reconnected on focus and by the periodic ask.
export const AUTO_AUTH_RECONNECT = true;

type Handle = { recheckAll(): void; stop(): void };

const asked = new Map<string, number>();
let clock = () => Date.now();
let running: Handle | null = null;

const problemKeys = (name?: string) => [
  ...new Set(
    problems()
      .filter((p) => name === undefined || p.name === name)
      .flatMap((p) => p.sessions.map((s) => s.key)),
  ),
];

const oldestFirst = (keys: string[]) =>
  [...keys]
    .sort((a, b) => (asked.get(a) ?? 0) - (asked.get(b) ?? 0))
    .slice(0, MCP_RECHECK_SESSIONS);

async function ask(keys: string[]) {
  if (!keys.length) return;
  const at = clock();
  for (const key of keys) asked.set(key, at);
  let open: Set<string> | undefined;
  try {
    open = new Set((await agentList()).filter((s) => s.state !== "closed").map((s) => s.key));
  } catch {}
  await Promise.all(
    keys.map(async (key) => {
      if (open && !open.has(key)) return dropSession(key);
      try {
        const rows = await agentMcpStatus(key);
        const cwd = entries().get(key)?.cwd;
        if (cwd !== undefined) setFromStatus(key, cwd, rows);
      } catch (e) {
        if (String(e).startsWith("unknown session")) dropSession(key);
      }
    }),
  );
}

export const recheckAll = () => running?.recheckAll();

/** Reconnects `name` in every open session that has it as a problem, and `key`, then asks each. */
export async function reconnectEverywhere(name: string, key?: string): Promise<boolean> {
  const keys = [...new Set([...(key ? [key] : []), ...oldestFirst(problemKeys(name))])].slice(
    0,
    MCP_RECHECK_SESSIONS,
  );
  const done = await Promise.all(
    keys.map((k) =>
      agentMcpReconnect(k, name).then(
        () => true,
        () => false,
      ),
    ),
  );
  await ask(keys);
  if (running) void ask(oldestFirst(problemKeys().filter((k) => !keys.includes(k))));
  return !done.includes(false);
}

export function startRecheck(now: () => number = () => Date.now()): Handle {
  if (running) return running;
  clock = now;
  const seen = new WeakSet<Entry>();
  const timers = new Set<ReturnType<typeof setTimeout>>();
  let every: ReturnType<typeof setInterval> | undefined;
  const all = () => void ask(oldestFirst(problemKeys()));
  const changed = () => {
    const map = entries();
    for (const key of asked.keys()) if (!map.has(key)) asked.delete(key);
    for (const [key, e] of map)
      if (e.ready && !seen.has(e)) {
        seen.add(e);
        const t = setTimeout(
          () => {
            timers.delete(t);
            if (problemKeys().includes(key)) void ask([key]);
          },
          Math.max(0, e.at + MCP_READY_RECHECK_MS - clock()),
        );
        timers.add(t);
      }
    if (problems().length) every ??= setInterval(all, MCP_RECHECK_MS);
    else if (every) {
      clearInterval(every);
      every = undefined;
    }
  };
  request.ask = changed;
  window.addEventListener("focus", all);
  changed();
  const handle: Handle = {
    recheckAll: all,
    stop() {
      window.removeEventListener("focus", all);
      clearInterval(every);
      if (running === handle) {
        running = null;
        request.ask = undefined;
        request.asking = false;
      }
      for (const t of timers) clearTimeout(t);
    },
  };
  running = handle;
  return handle;
}
