import { useEffect, useReducer, useRef } from "react";
import type { SessionRef } from "../agent-types";
import { activityReport } from "../api";
import { continues, subscribeContinues } from "./continuesList";
import type { WorkspaceState } from "./store";

const GAP_MS = 250;
// A refused write keeps its value in this window until another window writes the key.
const overlay: Record<string, boolean> = {};
const subs = new Set<() => void>();

export function readSwitch(key: string): boolean {
  if (key in overlay) return overlay[key];
  try {
    return localStorage.getItem(key) !== "0";
  } catch {
    return true;
  }
}

export function writeSwitch(key: string, on: boolean): void {
  try {
    localStorage.setItem(key, on ? "1" : "0");
    delete overlay[key];
  } catch {
    overlay[key] = on;
  }
  for (const f of subs) f();
}

export function subscribeSwitches(fn: () => void): () => void {
  subs.add(fn);
  return () => {
    subs.delete(fn);
  };
}

window.addEventListener("storage", (e) => {
  if (e.key === null) for (const k in overlay) delete overlay[k];
  else delete overlay[e.key];
  for (const f of subs) f();
});

function sessionsOf(s: WorkspaceState, names: (key: string) => string): SessionRef[] {
  const out: SessionRef[] = [];
  const add = (key: string, kind: SessionRef["kind"], state: SessionRef["state"] | null) => {
    if (state) out.push({ key, name: names(key), kind, state, at: null });
  };
  for (const l of s.live) {
    const waits = l.state === "waiting" || s.attention[l.key] === "needsYou";
    add(l.key, "chat", l.state === "running" ? "working" : waits ? "waiting" : null);
  }
  for (const t of s.tabs) {
    if (t.kind !== "terminal" || t.exited !== null) continue;
    const works = s.terminalWorking.includes(t.ptyId);
    add(
      t.ptyId,
      "terminal",
      works ? "working" : s.attention[t.id] === "needsYou" ? "waiting" : null,
    );
  }
  return [...out, ...continues()];
}

/** Sends the window's working sessions and switches to the core. */
export function useActivityReport(state: WorkspaceState, names: (key: string) => string): void {
  const [, bump] = useReducer((n: number) => n + 1, 0);
  const sent = useRef({ json: "", at: 0, timer: 0 });
  useEffect(() => {
    const a = subscribeContinues(bump);
    const b = subscribeSwitches(bump);
    return () => {
      a();
      b();
      clearTimeout(sent.current.timer);
    };
  }, []);
  const report = {
    sessions: sessionsOf(state, names),
    keepAwake: readSwitch("peroun.keepAwake"),
    displaySleep: readSwitch("peroun.keepAwakeDisplaySleep"),
    quitGuard: readSwitch("peroun.quitGuard"),
  };
  const json = JSON.stringify(report);
  // biome-ignore lint/correctness/useExhaustiveDependencies: the report's text is its identity
  useEffect(() => {
    const s = sent.current;
    clearTimeout(s.timer);
    if (json === s.json) return;
    const send = () => {
      s.json = json;
      s.at = Date.now();
      Promise.resolve()
        .then(() => activityReport(report))
        .catch(() => {});
    };
    const wait = s.at + GAP_MS - Date.now();
    if (wait > 0) s.timer = window.setTimeout(send, wait);
    else send();
  }, [json]);
}
