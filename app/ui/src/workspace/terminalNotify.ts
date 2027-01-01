// Attention from agents in terminals: marks their tabs and raises a notice. Loads after the
// first paint.
import { listen } from "@tauri-apps/api/event";
import { onPtyExit } from "../api";
import type { Action, WorkspaceState } from "./store";

export { TerminalNotifySettings } from "./TerminalNotifySettings";

type Kind = "working" | "waiting" | "finished";
export type TerminalAttention = { tab: string | null; kind: Kind };

// Only the kind and the tab id are kept: nothing else in the payload reaches a notice.
const parse = (p: unknown): TerminalAttention | null => {
  const { tab, kind } = (p ?? {}) as Record<string, unknown>;
  if (kind !== "working" && kind !== "waiting" && kind !== "finished") return null;
  if (tab !== null && typeof tab !== "string") return null;
  return { tab, kind };
};

// Unlistening answers a promise that rejects once the event bridge is gone.
const quietly = (f: () => unknown) => void Promise.resolve(f()).catch(() => {});

export function onTerminalAttention(cb: (e: TerminalAttention) => void): () => void {
  let stop: (() => void) | null = null;
  let gone = false;
  listen("terminal-attention", (ev) => {
    const e = parse(ev.payload);
    if (e) cb(e);
  }).then(
    (unlisten) => {
      if (gone) quietly(unlisten);
      else stop = unlisten;
    },
    () => {},
  );
  return () => {
    gone = true;
    if (stop) quietly(stop);
  };
}

/** Listens until the answer runs; `state` reads the workspace as it is now. */
export function start(dispatch: (a: Action) => void, state: () => WorkspaceState): () => void {
  const exits = Promise.resolve()
    .then(() => onPtyExit((p) => dispatch({ type: "terminalWorking", key: p.id, on: false })))
    .catch(() => undefined);
  const stop = onTerminalAttention(({ tab, kind }) => {
    if (kind === "working") {
      if (tab !== null) dispatch({ type: "terminalWorking", key: tab, on: true });
      return;
    }
    if (tab !== null) dispatch({ type: "terminalWorking", key: tab, on: false });
    const mark = kind === "waiting" ? "needsYou" : "finished";
    const said = kind === "waiting" ? "needs you" : "finished";
    let text = `An agent in another terminal ${said}`;
    let key = "";
    let visible = false;
    if (tab !== null) {
      const s = state();
      const id = `pty:${tab}`;
      const t = s.tabs.find((x) => x.id === id);
      if (t?.kind !== "terminal") return;
      text = `Terminal: ${t.title || "Terminal"} ${said}`;
      key = id;
      visible = s.panes.some((p) => p.active === id);
      dispatch({ type: "terminalAttention", tab, kind });
    }
    import("../notify").then(
      (m) => m.notifyAttention(text, mark, visible, key),
      () => {},
    );
  });
  return () => {
    stop();
    void exits.then((unlisten) => unlisten && quietly(unlisten));
  };
}
