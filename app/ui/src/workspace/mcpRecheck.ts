// Asks again for the plugin servers that still have a problem, and reconnects those that need a
// sign-in, since a session reads a sign-in made elsewhere only then; loaded with the first
// problem, it idles once none remains.
import { agentList } from "../api";
import { agentMcpReconnect, agentMcpStatus } from "../extensions/api";
import { dropSession, type Entry, entries, problems, request, setFromStatus } from "./mcpWatch";

export const MCP_RECHECK_MS = 30_000;
export const MCP_READY_RECHECK_MS = 3_000;
export const MCP_RECHECK_SESSIONS = 8;
// releaseLimits' values, kept here: importing them would add exports to the first chunk.
const MCP_AUTH_RETRY_MS = 30_000;
const MCP_AUTH_TICK_MS = 120_000;
const MCP_AUTH_TICK_TRIES = 5;
// A needs-sign-in server is also reconnected on focus and by the periodic ask.
export let AUTO_AUTH_RECONNECT = true;
export const setAutoAuthReconnect = (on: boolean) => {
  AUTO_AUTH_RECONNECT = on;
};

type Handle = { recheckAll(): void; stop(): void };
/** One session's needs-sign-in server: when it first showed, its last reconnect, periodic tries. */
type Slot = { shown: number; at: number; tries: number };
type Pair = [key: string, name: string];

const asked = new Map<string, number>();
const slots = new Map<string, Slot>();
let clock = () => Date.now();
let running: Handle | null = null;
let focused = false;

const slot = ([key, name]: Pair) => {
  const id = `${key}\n${name}`;
  const s = slots.get(id) ?? { shown: clock(), at: 0, tries: 0 };
  slots.set(id, s);
  return s;
};

const authPairs = () =>
  problems()
    .filter((p) => p.status === "needs-auth")
    .flatMap((p) => p.sessions.map((s): Pair => [s.key, p.name]));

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

// The needs-sign-in pairs `ok` takes, least recently reconnected first, in at most the sessions
// asked at once.
const pick = (ok: (s: Slot, now: number) => boolean) => {
  const now = clock();
  const keys = new Set<string>();
  const was = (p: Pair) => asked.get(p[0]) ?? 0;
  return authPairs()
    .filter((p) => ok(slot(p), now))
    .sort((a, b) => slot(a).at - slot(b).at || was(a) - was(b))
    .filter(([key]) => {
      if (!keys.has(key) && keys.size >= MCP_RECHECK_SESSIONS) return false;
      keys.add(key);
      return true;
    });
};

async function go(list: Pair[]) {
  const at = clock();
  for (const p of list) slot(p).at = at;
  if (list.length) await Promise.all(list.map((p) => agentMcpReconnect(...p).catch(() => {})));
  const keys = [...new Set([...list.map((p) => p[0]), ...oldestFirst(problemKeys())])];
  await ask(keys.slice(0, MCP_RECHECK_SESSIONS));
}

/** The owner's "Check now": reconnects every needs-sign-in server, then asks as the timer does. */
export const recheckAll = () =>
  void go(
    pick((s) => {
      s.tries = 0;
      return true;
    }),
  );

/** Reconnects `name` in every open session that has it as a problem, and `key`, then asks each. */
export async function reconnectEverywhere(name: string, key?: string): Promise<boolean> {
  const keys = [...new Set([...(key ? [key] : []), ...oldestFirst(problemKeys(name))])].slice(
    0,
    MCP_RECHECK_SESSIONS,
  );
  const at = clock();
  for (const k of keys) slot([k, name]).at = at;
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
  const focus = () => {
    focused = true;
    void go(
      AUTO_AUTH_RECONNECT
        ? pick((s, now) => {
            s.tries = 0;
            return now - s.at >= MCP_AUTH_RETRY_MS;
          })
        : [],
    );
  };
  // Only the focused or last-focused window reconnects on the timer, once more than a tick apart.
  const tick = () => {
    const list =
      AUTO_AUTH_RECONNECT && (focused || document.hasFocus())
        ? pick(
            (s, now) =>
              now - s.shown > MCP_AUTH_TICK_MS &&
              now - s.at > MCP_AUTH_TICK_MS &&
              s.tries < MCP_AUTH_TICK_TRIES,
          )
        : [];
    for (const p of list) slot(p).tries++;
    void go(list);
  };
  const changed = () => {
    const map = entries();
    for (const key of asked.keys()) if (!map.has(key)) asked.delete(key);
    const shown = new Set<string>();
    for (const p of authPairs()) {
      slot(p);
      shown.add(p.join("\n"));
    }
    for (const id of slots.keys()) if (!shown.has(id)) slots.delete(id);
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
    if (problems().length) every ??= setInterval(tick, MCP_RECHECK_MS);
    else if (every) {
      clearInterval(every);
      every = undefined;
    }
  };
  request.ask = changed;
  window.addEventListener("focus", focus);
  changed();
  const handle: Handle = {
    recheckAll,
    stop() {
      window.removeEventListener("focus", focus);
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
