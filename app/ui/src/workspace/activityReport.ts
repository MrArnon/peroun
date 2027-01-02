import { useEffect, useReducer, useRef } from "react";
import type { Sent } from "./awakeReport";
import type { WorkspaceState } from "./store";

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

let body: typeof import("./awakeReport") | undefined;

/** Sends the window's working sessions and switches to the core. */
export function useActivityReport(state: WorkspaceState, names: (key: string) => string): void {
  const [, bump] = useReducer((n: number) => n + 1, 0);
  const sent = useRef<Sent>({ json: "", at: 0, timer: 0 });
  useEffect(() => {
    // null once unmounted
    let off: (() => void) | null | undefined;
    import("./awakeReport").then((m) => {
      body = m;
      if (off === null) return;
      off = m.watch(bump, sent.current);
      bump();
    });
    return () => {
      off?.();
      off = null;
    };
  }, []);
  useEffect(() => {
    body?.send(state, names, sent.current);
  });
}
