import type { PowerView, SessionRef } from "../agent-types";
import { activityReport, onPowerState, powerState } from "../api";
import { readSwitch, SWITCH_EVENT } from "./activityReport";
import { continues, subscribeContinues } from "./continuesList";
import type { WorkspaceState } from "./store";

const GAP_MS = 250;
const SWITCHES = ["peroun.keepAwake", "peroun.keepAwakeDisplaySleep", "peroun.quitGuard"];

/** What the host keeps between renders: the report seen last, the one sent, when, the timer. */
export type Sent = { seen?: string; json: string; at: number; timer: number };

/** Calls `bump` when a switch or the continues change; the result stops it. */
export function watch(bump: () => void, s: Sent): () => void {
  const stored = (e: StorageEvent) => SWITCHES.includes(e.key ?? SWITCHES[0]) && bump();
  addEventListener(SWITCH_EVENT, bump);
  addEventListener("storage", stored);
  const off = subscribeContinues(bump);
  return () => {
    removeEventListener(SWITCH_EVENT, bump);
    removeEventListener("storage", stored);
    off();
    clearTimeout(s.timer);
  };
}

/** Sends the window's working sessions and switches, at most once per `GAP_MS`, on change only. */
export function send(state: WorkspaceState, names: (key: string) => string, s: Sent): void {
  const sessions: SessionRef[] = [];
  const add = (key: string, kind: SessionRef["kind"], v: SessionRef["state"] | null) =>
    v && sessions.push({ key, name: names(key), kind, state: v, at: null });
  const waits = (key: string) => state.attention[key] === "needsYou";
  for (const l of state.live)
    add(
      l.key,
      "chat",
      l.state === "running" ? "working" : l.state === "waiting" || waits(l.key) ? "waiting" : null,
    );
  for (const t of state.tabs)
    if (t.kind === "terminal" && t.exited === null)
      add(
        t.ptyId,
        "terminal",
        state.terminalWorking.includes(t.ptyId) ? "working" : waits(t.id) ? "waiting" : null,
      );
  const report = {
    sessions: [...sessions, ...continues().map((c) => ({ ...c, name: c.name || names(c.key) }))],
    keepAwake: readSwitch(SWITCHES[0]),
    displaySleep: readSwitch(SWITCHES[1]),
    quitGuard: readSwitch(SWITCHES[2]),
  };
  const json = JSON.stringify(report);
  if (json === s.seen) return;
  s.seen = json;
  clearTimeout(s.timer);
  if (json === s.json) return;
  s.timer = window.setTimeout(
    () => {
      s.json = json;
      s.at = Date.now();
      Promise.resolve()
        .then(() => activityReport(report))
        .catch(() => {});
    },
    Math.max(0, s.at + GAP_MS - Date.now()),
  );
}

/** Follows the core's keep-awake state; a pushed state wins over the first read. */
export function watchPower(set: (f: (cur: PowerView | null) => PowerView | null) => void) {
  const off = onPowerState((v) => set(() => v));
  Promise.resolve()
    .then(powerState)
    .then(
      (v) => v && set((cur) => cur ?? v),
      () => {},
    );
  return off;
}
