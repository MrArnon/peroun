import { useEffect, useReducer, useRef } from "react";
import type { SessionRef } from "../agent-types";
import { activityReport } from "../api";
import { continues, subscribeContinues } from "./continuesList";
import type { WorkspaceState } from "./store";

const GAP_MS = 250;
const SWITCHES = ["peroun.keepAwake", "peroun.keepAwakeDisplaySleep", "peroun.quitGuard"];
/** Switch values this window could not store, by key. */
export const refusedSwitches: Record<string, boolean> = {};
/** Dispatched on the window when a switch changes in it. */
export const SWITCH_EVENT = "peroun-switch";

export function readSwitch(key: string): boolean {
  try {
    return refusedSwitches[key] ?? localStorage.getItem(key) !== "0";
  } catch {
    return true;
  }
}

/** Sends the window's working sessions and switches to the core. */
export function useActivityReport(state: WorkspaceState, names: (key: string) => string): void {
  const [, bump] = useReducer((n: number) => n + 1, 0);
  const sent = useRef({ json: "", at: 0, timer: 0 });
  useEffect(() => {
    const stored = (e: StorageEvent) => (e.key === null || SWITCHES.includes(e.key)) && bump();
    addEventListener(SWITCH_EVENT, bump);
    addEventListener("storage", stored);
    const off = subscribeContinues(bump);
    return () => {
      removeEventListener(SWITCH_EVENT, bump);
      removeEventListener("storage", stored);
      off();
      clearTimeout(sent.current.timer);
    };
  }, []);
  const sessions: SessionRef[] = [];
  const add = (key: string, kind: SessionRef["kind"], s: SessionRef["state"] | null) =>
    s && sessions.push({ key, name: names(key), kind, state: s, at: null });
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
    sessions: [...sessions, ...continues()],
    keepAwake: readSwitch(SWITCHES[0]),
    displaySleep: readSwitch(SWITCHES[1]),
    quitGuard: readSwitch(SWITCHES[2]),
  };
  const json = JSON.stringify(report);
  // biome-ignore lint/correctness/useExhaustiveDependencies: the report's text is its identity
  useEffect(() => {
    const s = sent.current;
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
      s.at + GAP_MS - Date.now(),
    );
  }, [json]);
}
