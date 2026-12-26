import type { LiveSession } from "../api";
import {
  type Action,
  chatTabOrder,
  type Tab,
  type TranscriptSource,
  type ViewerMode,
  type WorkspaceState,
} from "./store";

export const MAX_CLOSED = 10;

export type ClosedTab =
  | { kind: "chat"; agentSessionId: string; cwd: string; title: string }
  | { kind: "transcript"; session: TranscriptSource }
  | { kind: "changes"; key: string; cwd: string }
  | {
      kind: "viewer";
      path: string;
      line: number | null;
      column?: number | null;
      mode: ViewerMode;
      cwd: string | null;
    };

const closed: ClosedTab[] = [];

export function pushClosed(t: ClosedTab): void {
  if (closed.push(t) > MAX_CLOSED) closed.shift();
}

export function popClosed(): ClosedTab | null {
  return closed.pop() ?? null;
}

export function closedCount(): number {
  return closed.length;
}

/** What the session keys need from the workspace, which loads this module on demand. */
export type KeyContext = {
  state: WorkspaceState;
  dispatch: (a: Action) => void;
  /** The focused pane's active tab id. */
  front: string;
  /** The chat tab activated last. */
  last: string;
  /** Sessions the host has reported closed. */
  closed: Set<string>;
  /** Sessions whose close the user confirmed. */
  closing: Set<string>;
  resume: (agentSessionId: string, cwd: string, paneId: number) => unknown;
};

export function remember(t: Tab, agentSessionId: string | null | undefined): void {
  if (t.kind === "chat" && agentSessionId)
    pushClosed({ kind: "chat", agentSessionId, cwd: t.cwd, title: t.title });
  if (t.kind === "transcript")
    pushClosed({ kind: "transcript", session: { id: t.sessionId, title: t.title, cwd: t.cwd } });
  if (t.kind === "changes") pushClosed({ kind: "changes", key: t.key, cwd: t.cwd });
  if (t.kind === "viewer") {
    const { path, line, column, mode, cwd } = t;
    pushClosed({ kind: "viewer", path, line, column, mode, cwd });
  }
}

// The host's close event decides; a close the user confirmed only marks the row.
const hostOpen = ({ closed, closing }: KeyContext, l: LiveSession) =>
  !closed.has(l.key) && (l.state !== "closed" || closing.has(l.key));

export function reopenTab(c: KeyContext) {
  const { state, dispatch } = c;
  for (let t = popClosed(); t; t = popClosed()) {
    if (t.kind === "transcript") return dispatch({ type: "openTranscript", session: t.session });
    if (t.kind === "viewer") {
      const { path, line, column, mode, cwd } = t;
      return dispatch({
        type: "openViewer",
        path,
        line: line ?? undefined,
        column: column ?? undefined,
        ...(mode === "edit" ? { edit: true } : { mode }),
        cwd: cwd ?? undefined,
      });
    }
    if (t.kind === "changes") {
      const key = t.key;
      if (state.chatSessions[key] ?? state.live.find((l) => l.key === key))
        return dispatch({ type: "openChanges", key, cwd: t.cwd });
      continue;
    }
    const id = t.agentSessionId;
    const l = state.live.find((x) => x.agentSessionId === id && hostOpen(c, x));
    if (!l) return void c.resume(id, t.cwd, state.focus);
    dispatch({ type: "addChat", session: l });
    return dispatch({ type: "activate", tabId: `chat:${l.key}` });
  }
}

/** Activates the next (`by` 1) or previous (-1) chat tab, wrapping, and returns its id. */
export function cycleSession({ state, dispatch, front, last }: KeyContext, by: number) {
  const order = chatTabOrder(state);
  const at = Math.max(order.indexOf(last), by > 0 ? -1 : 0);
  const to = order[(at + by + order.length) % order.length];
  if (!to || to === front) return undefined;
  dispatch({ type: "activate", tabId: to });
  return to;
}
