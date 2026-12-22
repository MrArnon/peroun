import type { AgentEvent } from "../agent-types";
import type { AgentState, LiveSession } from "../api";

export type Tab =
  | { id: string; kind: "transcript" }
  | { id: string; kind: "chat"; key: string; title: string; cwd: string }
  | { id: string; kind: "terminal"; ptyId: string; sessionId: string; exited: number | null };

export type Pane = { id: number; tabs: string[]; active: string | null; error: string | null };

export type WorkspaceState = {
  tabs: Tab[];
  panes: Pane[];
  focus: number;
  live: LiveSession[];
  nextPane: number;
};

export type PtyEntry = { id: string; sessionId: string; exited: number | null };

export type Layout = {
  panes: { tabs: string[]; active: string | null }[];
  focus: number;
};

export type Action =
  | { type: "restore"; sessions: LiveSession[]; ptys: PtyEntry[]; layout: Layout | null }
  | { type: "dismissLive"; key: string }
  | { type: "addChat"; session: LiveSession }
  | { type: "addTerminal"; ptyId: string; sessionId: string }
  | { type: "activate"; tabId: string }
  | { type: "removeTab"; tabId: string }
  | { type: "split" }
  | { type: "closePane"; paneId: number }
  | { type: "focusPane"; paneId: number }
  | { type: "liveState"; key: string; state: AgentState }
  | { type: "agentSession"; key: string; agentSessionId: string }
  | { type: "replaceChat"; oldKey: string; session: LiveSession }
  | { type: "error"; paneId: number; message: string | null };

export const MAX_PANES = 4;
export const TRANSCRIPT_TAB = "transcript";

export const initialWorkspace = (): WorkspaceState => ({
  tabs: [{ id: TRANSCRIPT_TAB, kind: "transcript" }],
  panes: [{ id: 1, tabs: [TRANSCRIPT_TAB], active: TRANSCRIPT_TAB, error: null }],
  focus: 1,
  live: [],
  nextPane: 2,
});

const LAYOUT_KEY = "peroun.workspace.layout";

export function layoutOf(state: WorkspaceState): Layout {
  return {
    panes: state.panes.map((p) => ({ tabs: p.tabs, active: p.active })),
    focus: Math.max(
      0,
      state.panes.findIndex((p) => p.id === state.focus),
    ),
  };
}

export function saveLayout(layout: Layout): void {
  try {
    localStorage.setItem(LAYOUT_KEY, JSON.stringify(layout));
  } catch {
    // Layout persistence is a convenience; storage may be blocked.
  }
}

export function loadLayout(): Layout | null {
  try {
    const raw = localStorage.getItem(LAYOUT_KEY);
    if (!raw) return null;
    const v = JSON.parse(raw) as Layout;
    const ok =
      Array.isArray(v.panes) &&
      v.panes.length > 0 &&
      v.panes.length <= MAX_PANES &&
      v.panes.every((p) => Array.isArray(p.tabs) && p.tabs.every((t) => typeof t === "string"));
    return ok ? v : null;
  } catch {
    return null;
  }
}

function applyLayout(state: WorkspaceState, layout: Layout): WorkspaceState {
  const known = new Set(state.tabs.map((t) => t.id));
  const placed = new Set<string>();
  const panes: Pane[] = layout.panes.map((saved, i) => {
    const tabs = saved.tabs.filter((id) => known.has(id) && !placed.has(id));
    for (const id of tabs) placed.add(id);
    const active = saved.active && tabs.includes(saved.active) ? saved.active : (tabs[0] ?? null);
    return { id: i + 1, tabs, active, error: null };
  });
  const focus = Math.min(Math.max(layout.focus | 0, 0), panes.length - 1);
  for (const t of state.tabs) {
    if (placed.has(t.id)) continue;
    const target = panes[focus];
    target.tabs.push(t.id);
    target.active ??= t.id;
  }
  return { ...state, panes, focus: panes[focus].id, nextPane: panes.length + 1 };
}

export function lastSegment(path: string): string {
  const parts = path.split(/[\\/]+/).filter(Boolean);
  return parts[parts.length - 1] ?? path;
}

export const STATUS_LABEL: Record<AgentState, string> = {
  starting: "Starting",
  ready: "Ready",
  running: "Running",
  waiting: "Needs you",
  closed: "Closed",
};

export function stateFromEvent(event: AgentEvent): AgentState | null {
  switch (event.kind) {
    case "ready":
    case "turnEnd":
      return "ready";
    case "userMessage":
    case "textDelta":
    case "assistantMessage":
    case "toolResult":
      return "running";
    case "permissionRequest":
    case "questionRequest":
    case "planRequest":
      return "waiting";
    case "closed":
      return "closed";
    default:
      return null;
  }
}

const chatTab = (s: LiveSession): Tab => ({
  id: `chat:${s.key}`,
  kind: "chat",
  key: s.key,
  title: lastSegment(s.cwd),
  cwd: s.cwd,
});

const terminalTab = (p: PtyEntry): Tab => ({
  id: `pty:${p.id}`,
  kind: "terminal",
  ptyId: p.id,
  sessionId: p.sessionId,
  exited: p.exited,
});

function addTabs(state: WorkspaceState, added: Tab[], activate: boolean): WorkspaceState {
  const fresh = added.filter((t) => !state.tabs.some((x) => x.id === t.id));
  if (fresh.length === 0) return state;
  return {
    ...state,
    tabs: [...state.tabs, ...fresh],
    panes: state.panes.map((p) =>
      p.id === state.focus
        ? {
            ...p,
            tabs: [...p.tabs, ...fresh.map((t) => t.id)],
            active: activate ? fresh[0].id : p.active,
          }
        : p,
    ),
  };
}

function mergeLive(live: LiveSession[], incoming: LiveSession[]): LiveSession[] {
  const kept = live.filter((l) => !incoming.some((i) => i.key === l.key));
  return [...kept, ...incoming];
}

function removeTab(state: WorkspaceState, tabId: string): WorkspaceState {
  return {
    ...state,
    tabs: state.tabs.filter((t) => t.id !== tabId),
    panes: state.panes.map((p) => {
      if (!p.tabs.includes(tabId)) return p;
      const tabs = p.tabs.filter((t) => t !== tabId);
      const idx = p.tabs.indexOf(tabId);
      const active = p.active === tabId ? (tabs[Math.min(idx, tabs.length - 1)] ?? null) : p.active;
      return { ...p, tabs, active };
    }),
  };
}

function closePane(state: WorkspaceState, paneId: number): WorkspaceState {
  const idx = state.panes.findIndex((p) => p.id === paneId);
  if (idx < 0 || state.panes.length === 1) return state;
  const gone = state.panes[idx];
  const target = state.panes[idx === 0 ? 1 : idx - 1];
  const panes = state.panes
    .filter((p) => p.id !== paneId)
    .map((p) =>
      p.id === target.id
        ? { ...p, tabs: [...p.tabs, ...gone.tabs], active: p.active ?? gone.active }
        : p,
    );
  return { ...state, panes, focus: state.focus === paneId ? target.id : state.focus };
}

// The new session takes the old one's tab position, so a restart does not move the chat.
function replaceChat(state: WorkspaceState, oldKey: string, session: LiveSession): WorkspaceState {
  const oldId = `chat:${oldKey}`;
  const tab = chatTab(session);
  if (!state.tabs.some((t) => t.id === oldId)) {
    return reduce(state, { type: "addChat", session });
  }
  const swap = (id: string) => (id === oldId ? tab.id : id);
  return {
    ...state,
    live: mergeLive(
      state.live.filter((l) => l.key !== oldKey),
      [session],
    ),
    tabs: state.tabs.filter((t) => t.id !== tab.id).map((t) => (t.id === oldId ? tab : t)),
    panes: state.panes.map((p) => ({
      ...p,
      tabs: p.tabs.filter((id) => id !== tab.id).map(swap),
      active: p.active === null ? null : swap(p.active),
    })),
  };
}

export function reduce(state: WorkspaceState, a: Action): WorkspaceState {
  switch (a.type) {
    case "restore": {
      const open = a.sessions.filter((s) => s.state !== "closed");
      const next = addTabs(
        { ...state, live: mergeLive(state.live, a.sessions) },
        [...open.map(chatTab), ...a.ptys.map(terminalTab)],
        false,
      );
      if (a.layout) return applyLayout(next, a.layout);
      const first = open.map(chatTab).find((t) => !state.tabs.some((x) => x.id === t.id));
      return first ? reduce(next, { type: "activate", tabId: first.id }) : next;
    }
    case "dismissLive":
      return { ...state, live: state.live.filter((l) => l.key !== a.key) };
    case "addChat":
      return addTabs(
        { ...state, live: mergeLive(state.live, [a.session]) },
        [chatTab(a.session)],
        true,
      );
    case "addTerminal":
      return addTabs(
        state,
        [terminalTab({ id: a.ptyId, sessionId: a.sessionId, exited: null })],
        true,
      );
    case "activate": {
      const pane = state.panes.find((p) => p.tabs.includes(a.tabId));
      if (!pane) return state;
      return {
        ...state,
        focus: pane.id,
        panes: state.panes.map((p) => (p.id === pane.id ? { ...p, active: a.tabId } : p)),
      };
    }
    case "removeTab":
      return removeTab(state, a.tabId);
    case "split":
      if (state.panes.length >= MAX_PANES) return state;
      return {
        ...state,
        panes: [...state.panes, { id: state.nextPane, tabs: [], active: null, error: null }],
        focus: state.nextPane,
        nextPane: state.nextPane + 1,
      };
    case "closePane":
      return closePane(state, a.paneId);
    case "focusPane":
      return state.focus !== a.paneId && state.panes.some((p) => p.id === a.paneId)
        ? { ...state, focus: a.paneId }
        : state;
    case "liveState":
      return {
        ...state,
        live: state.live.map((l) => (l.key === a.key ? { ...l, state: a.state } : l)),
      };
    case "agentSession":
      return {
        ...state,
        live: state.live.map((l) =>
          l.key === a.key ? { ...l, agentSessionId: a.agentSessionId } : l,
        ),
      };
    case "replaceChat":
      return replaceChat(state, a.oldKey, a.session);
    case "error":
      return {
        ...state,
        panes: state.panes.map((p) => (p.id === a.paneId ? { ...p, error: a.message } : p)),
      };
  }
}
