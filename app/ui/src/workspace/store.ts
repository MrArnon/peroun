import type { AgentEvent } from "../agent-types";
import type { AgentState, LiveSession } from "../api";
import { type Attention, type AttentionInput, nextAttention } from "./attention";

export type Tab =
  | { id: string; kind: "start" }
  | { id: string; kind: "transcript"; sessionId: string; title: string; cwd: string | null }
  | { id: string; kind: "chat"; key: string; title: string; cwd: string }
  | { id: string; kind: "changes"; key: string; cwd: string; title: string }
  | {
      id: string;
      kind: "terminal";
      ptyId: string;
      sessionId: string;
      exited: number | null;
      title?: string;
      cwd?: string | null;
    }
  | ViewerTab;

export type ViewerTab = {
  id: string;
  kind: "viewer";
  path: string;
  title: string;
  line: number | null;
  column: number | null;
  mode: ViewerMode;
  cwd: string | null;
  /** Bumped by each open of an open tab, so the same line or mode applies again. */
  opened?: number;
  /** Opened by the configuration view as a config file. */
  config?: boolean;
};

export type Pane = {
  id: number;
  tabs: string[];
  active: string | null;
  error: string | null;
  size: number;
};

export type WorkspaceState = {
  tabs: Tab[];
  panes: Pane[];
  focus: number;
  prevFocus: number | null;
  unseen: string[];
  /** Per session key; only sessions with a chat tab carry one. */
  attention: Record<string, Attention>;
  /** When each attention entry took its state, in ms. */
  attentionSince: Record<string, number>;
  /** Terminal tabs whose agent reported working, by pty id. */
  terminalWorking: string[];
  windowFocused: boolean;
  live: LiveSession[];
  /** What restarting needs, per session key with a chat tab; kept after it leaves Live. */
  chatSessions: Record<string, LiveSession>;
  nextPane: number;
  /** Per folder: how many turns its sessions ended while a viewer tab showed a file of it. */
  viewerEpochs: Record<string, number>;
};

export type ViewerMode = "file" | "diff" | "edit";

export type PtyEntry = {
  id: string;
  sessionId: string;
  exited: number | null;
  title?: string;
  cwd?: string | null;
};

export type Layout = {
  panes: { tabs: string[]; active: string | null; size?: number }[];
  focus: number;
};

export type TranscriptSource = {
  id: string;
  title: string;
  cwd: string | null;
  projectCwd?: string | null;
};

export type Action =
  | { type: "restore"; sessions: LiveSession[]; ptys: PtyEntry[]; layout: Layout | null }
  | { type: "dismissLive"; key: string }
  | { type: "dismissLiveKeys"; keys: string[] }
  | { type: "addChat"; session: LiveSession; paneId?: number; afterTabId?: string }
  | { type: "openChanges"; key: string; cwd: string }
  | { type: "addTerminal"; ptyId: string; sessionId: string; title?: string; cwd?: string | null }
  | { type: "openTranscript"; session: TranscriptSource }
  | { type: "activate"; tabId: string }
  | { type: "removeTab"; tabId: string }
  | { type: "moveHere"; paneId: number }
  | { type: "moveTab"; tabId: string; paneId: number; index: number }
  | { type: "splitWithTab"; tabId: string; paneId: number; side: "left" | "right" }
  | { type: "split" }
  | { type: "closePane"; paneId: number }
  | { type: "focusPane"; paneId: number }
  | { type: "liveState"; key: string; state: AgentState }
  | { type: "activity"; key: string }
  | { type: "attention"; key: string; input: AttentionInput; pending: number }
  | { type: "pendingRequests"; key: string; pending: number }
  | { type: "windowFocus"; focused: boolean }
  | { type: "agentSession"; key: string; agentSessionId: string }
  | { type: "replaceChat"; oldKey: string; session: LiveSession }
  | { type: "error"; paneId: number; message: string | null }
  | {
      type: "openViewer";
      path: string;
      line?: number;
      column?: number;
      mode?: "file" | "diff";
      edit?: boolean;
      // The workspace places a side open before dispatching; the reducer ignores it.
      side?: boolean;
      cwd?: string;
      config?: boolean;
      paneId?: number;
      afterTabId?: string;
    }
  | { type: "setViewerMode"; tabId: string; mode: ViewerMode; line?: number }
  | { type: "turnEnded"; cwd: string }
  | { type: "resizePanes"; sizes: number[] }
  | { type: "retargetViewer"; from: string; to: string; tab?: string }
  | { type: "terminalAttention"; tab: string; kind: "waiting" | "finished" }
  | { type: "terminalWorking"; key: string; on: boolean };

export const MAX_PANES = 4;
/** The id 0.2.0 gave its permanent transcript tab; a fresh workspace still opens with it. */
export const START_TAB = "transcript";

/** Panes as the layout lists them, with ids from 1, keeping only known tabs and each tab once. */
function layoutPanes(layout: Layout, known: ReadonlySet<string>): Pane[] {
  const placed = new Set<string>();
  return layout.panes.map((saved, i) => {
    const kept: string[] = [];
    for (const id of saved.tabs) {
      if (known.has(id) && !placed.has(id)) {
        placed.add(id);
        kept.push(id);
      }
    }
    const active = saved.active && kept.includes(saved.active) ? saved.active : (kept[0] ?? null);
    return { id: i + 1, tabs: kept, active, error: null, size: saved.size ?? 1 };
  });
}

const clampFocus = (layout: Layout, count: number) =>
  Math.min(Math.max(layout.focus | 0, 0), count - 1);

/** The pane structure comes from the saved layout at once; its other tabs arrive with the restore. */
export function initialWorkspace(layout: Layout | null = null): WorkspaceState {
  const saved = layout ?? { panes: [{ tabs: [START_TAB], active: START_TAB }], focus: 0 };
  const start = saved.panes.some((p) => p.tabs.includes(START_TAB));
  const panes = layoutPanes(saved, new Set(start ? [START_TAB] : []));
  return {
    tabs: start ? [{ id: START_TAB, kind: "start" }] : [],
    panes,
    focus: panes[clampFocus(saved, panes.length)].id,
    prevFocus: null,
    unseen: [],
    attention: {},
    attentionSince: {},
    terminalWorking: [],
    windowFocused: true,
    live: [],
    chatSessions: {},
    nextPane: panes.length + 1,
    viewerEpochs: {},
  };
}

const LAYOUT_KEY = "peroun.workspace.layout";

export const EMPTY_LAYOUT: Layout = { panes: [{ tabs: [], active: null }], focus: 0 };

export const changesTabId = (key: string): string => `changes:${key}`;

export const viewerTabId = (path: string): string => `viewer:${path}`;

/** A DOM id for a tab id: IDREF lists split on whitespace, which file paths often hold. */
export const domId = (tabId: string): string =>
  tabId.replace(/[%\s]/g, (c) => `%${c.charCodeAt(0).toString(16).padStart(4, "0")}`);

const comparable = (p: string) =>
  /^([A-Za-z]:|\\\\)/.test(p) ? p.replace(/\\/g, "/").toLowerCase() : p;

export const inside = (folder: string, path: string) => {
  const f = comparable(folder).replace(/[\\/]+$/, "");
  const p = comparable(path);
  return p === f || (p.startsWith(f) && /[\\/]/.test(p[f.length] ?? ""));
};

/** Grows when a session in the tab's folder, or in a folder holding its file, ends a turn. */
export const viewerEpoch = (state: WorkspaceState, t: ViewerTab): number =>
  Object.entries(state.viewerEpochs).reduce(
    (n, [folder, e]) => (folder === t.cwd || inside(folder, t.path) ? n + e : n),
    0,
  );

// Changes and viewer tabs are not saved: a reload closes them, and a pane showing a Changes tab
// shows its chat.
export function layoutOf(state: WorkspaceState): Layout {
  const sized = state.panes.some((p) => p.size !== 1);
  return {
    panes: state.panes.map((p) => ({
      tabs: p.tabs.filter((id) => !/^(changes|viewer):/.test(id)),
      active: p.active?.startsWith("viewer:")
        ? null
        : (p.active?.replace(/^changes:/, "chat:") ?? null),
      ...(sized ? { size: Math.round(p.size * 1000) / 1000 } : {}),
    })),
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

/** Null when nothing is saved; a saved layout that cannot be used becomes one empty pane. */
export function loadLayout(): Layout | null {
  let raw: string | null;
  try {
    raw = localStorage.getItem(LAYOUT_KEY);
  } catch {
    return null;
  }
  if (!raw) return null;
  try {
    return parseLayout(JSON.parse(raw)) ?? EMPTY_LAYOUT;
  } catch {
    return EMPTY_LAYOUT;
  }
}

const isWeight = (v: unknown): v is number => typeof v === "number" && Number.isFinite(v) && v > 0;

function parseLayout(v: unknown): Layout | null {
  if (typeof v !== "object" || v === null) return null;
  const { panes, focus } = v as { panes?: unknown; focus?: unknown };
  if (!Array.isArray(panes)) return null;
  const parsed = panes
    .filter((p): p is { tabs: unknown[]; active?: unknown; size?: unknown } =>
      Array.isArray((p as { tabs?: unknown } | null)?.tabs),
    )
    .slice(0, MAX_PANES)
    .map((p) => ({
      tabs: p.tabs.filter((t): t is string => typeof t === "string"),
      active: typeof p.active === "string" ? p.active : null,
      size: isWeight(p.size) ? p.size : 1,
    }));
  if (parsed.length === 0) return null;
  return { panes: parsed, focus: typeof focus === "number" ? focus : 0 };
}

// Restored tabs go where the layout put them, into the panes as they are now, so anything
// done before the restore (a split, a tab opened or closed) survives.
function applyLayout(state: WorkspaceState, layout: Layout, added: Tab[]): WorkspaceState {
  const fresh = added.filter((t) => !state.tabs.some((x) => x.id === t.id));
  if (fresh.length === 0) return state;
  const tabs = [...state.tabs, ...fresh];
  const freshIds = new Set(fresh.map((t) => t.id));
  const wanted = layoutPanes(layout, new Set(tabs.map((t) => t.id)));
  const placed = new Set<string>();
  let panes = state.panes.map((p) => {
    const want = wanted.find((w) => w.id === p.id);
    const incoming = want?.tabs.filter((id) => freshIds.has(id)) ?? [];
    if (!want || incoming.length === 0) return p;
    for (const id of incoming) placed.add(id);
    const present = new Set([...p.tabs, ...incoming]);
    const ordered = [
      ...want.tabs.filter((id) => present.has(id)),
      ...p.tabs.filter((id) => !want.tabs.includes(id)),
    ];
    const savedActive = layout.panes[p.id - 1]?.active;
    const untouched = p.active === null || p.active === START_TAB;
    const active =
      untouched && savedActive && ordered.includes(savedActive)
        ? savedActive
        : (p.active ?? ordered[0]);
    return { ...p, tabs: ordered, active };
  });
  const rest = fresh.filter((t) => !placed.has(t.id)).map((t) => t.id);
  if (rest.length > 0) {
    panes = panes.map((p) =>
      p.id === state.focus ? { ...p, tabs: [...p.tabs, ...rest], active: p.active ?? rest[0] } : p,
    );
  }
  return { ...state, tabs, panes };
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
    case "promptsReturned":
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

const ACTIVITY = new Set([
  "textDelta",
  "assistantMessage",
  "permissionRequest",
  "questionRequest",
  "planRequest",
  "turnEnd",
]);

export const isActivity = (event: AgentEvent): boolean => ACTIVITY.has(event.kind);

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
  ...(p.title ? { title: p.title } : {}),
  ...(p.cwd ? { cwd: p.cwd } : {}),
});

const transcriptTab = (s: TranscriptSource): Tab => ({
  id: `transcript:${s.id}`,
  kind: "transcript",
  sessionId: s.id,
  title: s.title,
  cwd: s.projectCwd || s.cwd,
});

function addTabs(
  state: WorkspaceState,
  added: Tab[],
  activate: boolean,
  paneId?: number,
  afterTabId?: string,
): WorkspaceState {
  const fresh = added.filter((t) => !state.tabs.some((x) => x.id === t.id));
  if (fresh.length === 0) return state;
  const want = paneId ?? state.panes.find((p) => p.tabs.includes(afterTabId as string))?.id;
  const target = state.panes.some((p) => p.id === want) ? (want as number) : state.focus;
  const insert = (tabs: string[]) => {
    const at = tabs.indexOf(afterTabId as string) + 1 || tabs.length;
    return [...tabs.slice(0, at), ...fresh.map((t) => t.id), ...tabs.slice(at)];
  };
  return {
    ...state,
    tabs: [...state.tabs, ...fresh],
    focus: activate ? target : state.focus,
    panes: state.panes.map((p) =>
      p.id === target
        ? {
            ...p,
            tabs: insert(p.tabs),
            active: activate ? fresh[0].id : (p.active ?? fresh[0].id),
          }
        : p,
    ),
  };
}

function mergeLive(live: LiveSession[], incoming: LiveSession[]): LiveSession[] {
  const kept = live.filter((l) => !incoming.some((i) => i.key === l.key));
  return [...kept, ...incoming];
}

/** The pane that takes over when `idx` goes away: the one before it, or the next for the first. */
const neighbourOf = (panes: Pane[], idx: number) => panes[idx === 0 ? 1 : idx - 1];

function withoutTab(pane: Pane, tabId: string): Pane {
  if (!pane.tabs.includes(tabId)) return pane;
  const idx = pane.tabs.indexOf(tabId);
  const tabs = pane.tabs.filter((t) => t !== tabId);
  const active =
    pane.active === tabId ? (tabs[Math.min(idx, tabs.length - 1)] ?? null) : pane.active;
  return { ...pane, tabs, active };
}

/** A pane whose last tab left closes, unless it is the only pane. */
function dropEmptied(state: WorkspaceState, before: Pane[]): WorkspaceState {
  const had = (id: number) => (before.find((b) => b.id === id)?.tabs.length ?? 0) > 0;
  const idx = state.panes.findIndex((p) => p.tabs.length === 0 && had(p.id));
  if (idx < 0 || state.panes.length === 1) return state;
  const gone = state.panes[idx];
  const target = neighbourOf(state.panes, idx);
  return {
    ...state,
    panes: state.panes
      .filter((p) => p.id !== gone.id)
      .map((p) => (p.id === target.id ? { ...p, size: p.size + gone.size } : p)),
    focus: state.focus === gone.id ? target.id : state.focus,
  };
}

function removeTab(state: WorkspaceState, tabId: string): WorkspaceState {
  const next = {
    ...state,
    tabs: state.tabs.filter((t) => t.id !== tabId),
    panes: state.panes.map((p) => withoutTab(p, tabId)),
  };
  return dropEmptied(next, state.panes);
}

/** Moves the active tab of the last focused other pane into `paneId`. */
function moveHere(state: WorkspaceState, paneId: number): WorkspaceState {
  const others = state.panes.filter((p) => p.id !== paneId && p.active !== null);
  const source = others.find((p) => p.id === state.prevFocus) ?? others[0];
  if (!source?.active || !state.panes.some((p) => p.id === paneId)) return state;
  const tabId = source.active;
  const panes = state.panes.map((p) =>
    p.id === source.id
      ? withoutTab(p, tabId)
      : p.id === paneId
        ? { ...p, tabs: [...p.tabs, tabId], active: tabId }
        : p,
  );
  return dropEmptied({ ...state, panes, focus: paneId }, state.panes);
}

export const canSplit = (state: WorkspaceState): boolean => state.panes.length < MAX_PANES;

function moveTab(
  state: WorkspaceState,
  tabId: string,
  paneId: number,
  index: number,
): WorkspaceState {
  const source = state.panes.find((p) => p.tabs.includes(tabId));
  const target = state.panes.find((p) => p.id === paneId);
  if (!source || !target) return state;
  const rest = target.tabs.filter((t) => t !== tabId);
  const at = Math.min(Math.max(index, 0), rest.length);
  const settled =
    target.tabs.indexOf(tabId) === at && target.active === tabId && state.focus === paneId;
  if (settled) return state;
  const panes = state.panes.map((p) =>
    p.id === paneId
      ? { ...p, tabs: [...rest.slice(0, at), tabId, ...rest.slice(at)], active: tabId }
      : p.id === source.id
        ? withoutTab(p, tabId)
        : p,
  );
  return dropEmptied({ ...state, panes, focus: paneId }, state.panes);
}

function splitWithTab(
  state: WorkspaceState,
  tabId: string,
  paneId: number,
  side: "left" | "right",
): WorkspaceState {
  const source = state.panes.find((p) => p.tabs.includes(tabId));
  const at = state.panes.findIndex((p) => p.id === paneId);
  if (!canSplit(state) || !source || at < 0) return state;
  if (source.id === paneId && source.tabs.length === 1) return state;
  const half = state.panes[at].size / 2;
  const pane: Pane = { id: state.nextPane, tabs: [tabId], active: tabId, error: null, size: half };
  const kept = state.panes.map((p) => {
    const left = p.id === source.id ? withoutTab(p, tabId) : p;
    return p.id === paneId ? { ...left, size: half } : left;
  });
  const cut = side === "left" ? at : at + 1;
  const panes = [...kept.slice(0, cut), pane, ...kept.slice(cut)];
  return dropEmptied(
    { ...state, panes, focus: pane.id, nextPane: state.nextPane + 1 },
    state.panes,
  );
}

export const canMoveHere = (state: WorkspaceState, paneId: number): boolean =>
  state.panes.some((p) => p.id !== paneId && p.active !== null);

function closePane(state: WorkspaceState, paneId: number): WorkspaceState {
  const idx = state.panes.findIndex((p) => p.id === paneId);
  if (idx < 0 || state.panes.length === 1) return state;
  const gone = state.panes[idx];
  const target = neighbourOf(state.panes, idx);
  const panes = state.panes
    .filter((p) => p.id !== paneId)
    .map((p) =>
      p.id === target.id
        ? {
            ...p,
            tabs: [...p.tabs, ...gone.tabs],
            active: p.active ?? gone.active,
            size: p.size + gone.size,
          }
        : p,
    );
  return { ...state, panes, focus: state.focus === paneId ? target.id : state.focus };
}

function swapTab(state: WorkspaceState, oldId: string, tab: Tab): WorkspaceState {
  const swap = (id: string) => (id === oldId ? tab.id : id);
  return {
    ...state,
    tabs: state.tabs.filter((t) => t.id !== tab.id).map((t) => (t.id === oldId ? tab : t)),
    panes: state.panes.map((p) => ({
      ...p,
      tabs: p.tabs.filter((id) => id !== tab.id).map(swap),
      active: p.active === null ? null : swap(p.active),
    })),
  };
}

// The new session takes the old one's tab position, so a restart does not move the chat.
function replaceChat(state: WorkspaceState, oldKey: string, session: LiveSession): WorkspaceState {
  const oldId = `chat:${oldKey}`;
  if (!state.tabs.some((t) => t.id === oldId)) {
    return step(state, { type: "addChat", session });
  }
  const next = swapTab(
    {
      ...state,
      live: mergeLive(
        state.live.filter((l) => l.key !== oldKey),
        [session],
      ),
    },
    oldId,
    chatTab(session),
  );
  const changes = next.tabs.find((t) => t.id === changesTabId(oldKey));
  return changes?.kind === "changes"
    ? swapTab(next, changes.id, { ...changes, id: changesTabId(session.key), key: session.key })
    : next;
}

// A transcript opened from the start tab takes its place.
function openTranscript(state: WorkspaceState, session: TranscriptSource): WorkspaceState {
  const tab = transcriptTab(session);
  if (state.tabs.some((t) => t.id === tab.id))
    return step(state, { type: "activate", tabId: tab.id });
  const focused = state.panes.find((p) => p.id === state.focus);
  if (focused?.active === START_TAB) return swapTab(state, START_TAB, tab);
  return addTabs(state, [tab], true);
}

function activityFor(state: WorkspaceState, key: string): WorkspaceState {
  const id = `chat:${key}`;
  if (state.unseen.includes(id) || !state.tabs.some((t) => t.id === id)) return state;
  const shown = state.panes.find((p) => p.id === state.focus)?.active === id;
  return shown ? state : { ...state, unseen: [...state.unseen, id] };
}

/** The session whose chat is in front of the user: the focused pane's tab, while the window has focus. */
function shownKey(state: WorkspaceState): string | null {
  if (!state.windowFocused) return null;
  const id = state.panes.find((p) => p.id === state.focus)?.active;
  const tab = state.tabs.find((t) => t.id === id);
  return tab?.kind === "chat" ? tab.key : null;
}

function setAttention(state: WorkspaceState, key: string, next: Attention | null): WorkspaceState {
  const prev = state.attention[key] ?? null;
  if (prev === next || !state.tabs.some((t) => t.id === `chat:${key}`)) return state;
  const { [key]: _, ...rest } = state.attention;
  return { ...state, attention: next ? { ...rest, [key]: next } : rest };
}

// A notice's or a mark's key: a session's, or a terminal tab's own id.
export const tabOfKey = (key: string) => (key.startsWith("pty:") ? key : `chat:${key}`);

/** Drops marks of tabs that are gone, and the finished or failed mark of the chat now shown. */
function settleAttention(state: WorkspaceState): WorkspaceState {
  const keys = Object.keys(state.attention);
  if (keys.length === 0) return state;
  const shown = state.panes.find((p) => p.id === state.focus)?.active;
  const ids = new Set(state.tabs.map((t) => t.id));
  // A terminal's key is its tab's id; its mark clears once shown.
  const kept = keys.filter((k) => {
    const id = tabOfKey(k);
    return ids.has(id) && (id !== shown || (id !== k && state.attention[k] === "needsYou"));
  });
  if (kept.length === keys.length) return state;
  return { ...state, attention: Object.fromEntries(kept.map((k) => [k, state.attention[k]])) };
}

/** True when the session's chat tab is the active tab of some pane. */
export function isSessionVisible(state: WorkspaceState, key: string): boolean {
  const id = `chat:${key}`;
  return (
    state.tabs.some((t) => t.id === id && t.kind === "chat") &&
    state.panes.some((p) => p.active === id)
  );
}

/** Chat tab ids in pane order, then tab order. */
export const chatTabOrder = (state: WorkspaceState): string[] =>
  state.panes.flatMap((p) => p.tabs.filter((id) => id.startsWith("chat:")));

/** Sessions that need the user, in Live sessions order. */
export const needingYou = (state: WorkspaceState): string[] =>
  [
    ...state.live.map((l) => l.key),
    ...Object.keys(state.attention).filter((k) => k.startsWith("pty:")),
  ].filter((k) => state.attention[k] === "needsYou");

function step(state: WorkspaceState, a: Action): WorkspaceState {
  switch (a.type) {
    case "restore": {
      const open = a.sessions.filter((s) => s.state !== "closed");
      const added = [...open.map(chatTab), ...a.ptys.map(terminalTab)];
      const withLive = { ...state, live: mergeLive(state.live, a.sessions) };
      if (a.layout) return applyLayout(withLive, a.layout, added);
      const next = addTabs(withLive, added, false);
      const first = open.map(chatTab).find((t) => !state.tabs.some((x) => x.id === t.id));
      return first ? step(next, { type: "activate", tabId: first.id }) : next;
    }
    case "dismissLive":
      return { ...state, live: state.live.filter((l) => l.key !== a.key) };
    case "dismissLiveKeys":
      return {
        ...state,
        live: state.live.filter((l) => !a.keys.includes(l.key)),
        attention: Object.fromEntries(
          Object.entries(state.attention).filter(([k]) => !a.keys.includes(k)),
        ),
      };
    case "addChat":
      return addTabs(
        { ...state, live: mergeLive(state.live, [a.session]) },
        [chatTab(a.session)],
        true,
        a.paneId,
        a.afterTabId,
      );
    case "openChanges": {
      const id = changesTabId(a.key);
      return state.tabs.some((t) => t.id === id)
        ? step(state, { type: "activate", tabId: id })
        : addTabs(
            state,
            [
              {
                id,
                kind: "changes",
                key: a.key,
                cwd: a.cwd,
                title: `Changes — ${lastSegment(a.cwd)}`,
              },
            ],
            true,
            undefined,
            `chat:${a.key}`,
          );
    }
    case "addTerminal":
      return addTabs(
        state,
        [
          terminalTab({
            id: a.ptyId,
            sessionId: a.sessionId,
            exited: null,
            title: a.title,
            cwd: a.cwd,
          }),
        ],
        true,
      );
    case "openTranscript":
      return openTranscript(state, a.session);
    case "activate": {
      const pane = state.panes.find((p) => p.tabs.includes(a.tabId));
      if (!pane) return state;
      if (state.focus === pane.id && pane.active === a.tabId) return state;
      return {
        ...state,
        focus: pane.id,
        panes: state.panes.map((p) => (p.id === pane.id ? { ...p, active: a.tabId } : p)),
      };
    }
    case "removeTab":
      return removeTab(state, a.tabId);
    case "moveHere":
      return moveHere(state, a.paneId);
    case "moveTab":
      return moveTab(state, a.tabId, a.paneId, a.index);
    case "splitWithTab":
      return splitWithTab(state, a.tabId, a.paneId, a.side);
    case "split": {
      if (!canSplit(state)) return state;
      const at = state.panes.findIndex((p) => p.id === state.focus) + 1;
      const half = (state.panes[at - 1]?.size ?? 2) / 2;
      const pane: Pane = { id: state.nextPane, tabs: [], active: null, error: null, size: half };
      const panes = state.panes.map((p, i) => (i === at - 1 ? { ...p, size: half } : p));
      return {
        ...state,
        panes: [...panes.slice(0, at), pane, ...panes.slice(at)],
        focus: pane.id,
        nextPane: state.nextPane + 1,
      };
    }
    case "closePane":
      return closePane(state, a.paneId);
    case "resizePanes":
      if (a.sizes.length !== state.panes.length || !a.sizes.every(isWeight)) return state;
      return { ...state, panes: state.panes.map((p, i) => ({ ...p, size: a.sizes[i] as number })) };
    case "focusPane":
      return state.focus !== a.paneId && state.panes.some((p) => p.id === a.paneId)
        ? { ...state, focus: a.paneId }
        : state;
    case "liveState":
      return state.live.some((l) => l.key === a.key && l.state !== a.state)
        ? {
            ...state,
            live: state.live.map((l) => (l.key === a.key ? { ...l, state: a.state } : l)),
          }
        : state;
    case "activity":
      return activityFor(state, a.key);
    case "attention": {
      const prev = state.attention[a.key] ?? null;
      const shown = shownKey(state) === a.key;
      return setAttention(state, a.key, nextAttention(prev, a.input, shown, a.pending));
    }
    case "pendingRequests":
      return a.pending > 0 ? setAttention(state, a.key, "needsYou") : state;
    case "windowFocus":
      return state.windowFocused === a.focused ? state : { ...state, windowFocused: a.focused };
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
    case "openViewer":
      return openViewer(state, a);
    case "retargetViewer":
      return retarget(state, a);
    // Settling drops the mark when the tab is gone or shown.
    case "terminalAttention":
      return {
        ...state,
        attention: {
          ...state.attention,
          [`pty:${a.tab}`]: a.kind === "waiting" ? "needsYou" : "finished",
        },
      };
    case "terminalWorking": {
      const has = state.terminalWorking.includes(a.key);
      if (has === a.on || (a.on && !state.tabs.some((t) => t.id === `pty:${a.key}`))) return state;
      const rest = state.terminalWorking.filter((k) => k !== a.key);
      return { ...state, terminalWorking: a.on ? [...rest, a.key] : rest };
    }
    case "setViewerMode": {
      const t = state.tabs.find((x) => x.id === a.tabId);
      if (t?.kind !== "viewer") return state;
      const next = { ...t, mode: a.mode, line: a.line ?? t.line, opened: (t.opened ?? 0) + 1 };
      return { ...state, tabs: state.tabs.map((x) => (x === t ? next : x)) };
    }
    case "turnEnded": {
      const shown = state.tabs.some(
        (t) => t.kind === "viewer" && (t.cwd === a.cwd || inside(a.cwd, t.path)),
      );
      const e = state.viewerEpochs;
      return shown ? { ...state, viewerEpochs: { ...e, [a.cwd]: (e[a.cwd] ?? 0) + 1 } } : state;
    }
  }
}

// Viewer tabs of `from` or under it take the path with `from` replaced by `to`, keeping their
// place; a tab already on a new path closes.
function retarget(
  state: WorkspaceState,
  a: Extract<Action, { type: "retargetViewer" }>,
): WorkspaceState {
  const paths = new Map<string, string>();
  for (const t of state.tabs) {
    const rest = t.kind === "viewer" ? t.path.slice(a.from.length) : "";
    if (t.kind === "viewer" && (!a.tab || t.id === a.tab) && t.path.startsWith(a.from))
      if (/^([\\/]|$)/.test(rest)) paths.set(t.id, a.to + rest);
  }
  if (!paths.size) return state;
  let s = state;
  for (const path of paths.values())
    if (!paths.has(viewerTabId(path))) s = removeTab(s, viewerTabId(path));
  const idOf = (id: string) => {
    const path = paths.get(id);
    return path === undefined ? id : viewerTabId(path);
  };
  s = {
    ...s,
    tabs: s.tabs.map((t) => {
      const path = paths.get(t.id);
      return path === undefined ? t : { ...t, id: idOf(t.id), path, title: lastSegment(path) };
    }),
    panes: s.panes.map((p) => ({
      ...p,
      tabs: p.tabs.map(idOf),
      active: p.active && idOf(p.active),
    })),
  };
  // Save As moves the tab in front; it stays there.
  return a.tab && paths.has(a.tab) ? step(s, { type: "activate", tabId: idOf(a.tab) }) : s;
}

// One tab per file: opening it again shows that tab at the new line and mode; edit mode stays.
function openViewer(
  state: WorkspaceState,
  a: Extract<Action, { type: "openViewer" }>,
): WorkspaceState {
  const id = viewerTabId(a.path);
  const line = a.line ?? null;
  const column = a.column ?? null;
  const old = state.tabs.find((t) => t.id === id);
  if (old?.kind === "viewer") {
    const mode: ViewerMode = a.edit || old.mode === "edit" ? "edit" : (a.mode ?? "file");
    const opened = (old.opened ?? 0) + 1;
    const config = old.config || a.config ? { config: true } : {};
    const tabs = state.tabs.map((t) =>
      t === old ? { ...old, line, column, mode, opened, ...config } : t,
    );
    return step({ ...state, tabs }, { type: "activate", tabId: id });
  }
  const tab: Tab = {
    id,
    kind: "viewer",
    path: a.path,
    title: lastSegment(a.path),
    line,
    column,
    mode: a.edit ? "edit" : (a.mode ?? "file"),
    cwd: a.cwd ?? null,
    ...(a.config ? { config: true } : {}),
  };
  return addTabs(state, [tab], true, a.paneId, a.afterTabId);
}

/** Takes in what Live knows of each chat tab's session and forgets sessions whose tab closed. */
function syncChatSessions(state: WorkspaceState): WorkspaceState {
  const open = new Set(state.tabs.flatMap((t) => (t.kind === "chat" ? [t.key] : [])));
  let changed = false;
  const kept: Record<string, LiveSession> = {};
  for (const [key, session] of Object.entries(state.chatSessions)) {
    if (open.has(key)) kept[key] = session;
    else changed = true;
  }
  for (const l of state.live) {
    if (open.has(l.key) && kept[l.key] !== l) {
      kept[l.key] = l;
      changed = true;
    }
  }
  return changed ? { ...state, chatSessions: kept } : state;
}

/** Tracks the previously focused pane and clears the unseen mark of whatever is now shown. */
export function reduce(state: WorkspaceState, a: Action): WorkspaceState {
  let next = step(state, a);
  if (next === state) return state;
  next = syncChatSessions(next);
  if (next.focus !== state.focus) next = { ...next, prevFocus: state.focus };
  if (next.unseen.length > 0) {
    const shown = next.panes.find((p) => p.id === next.focus)?.active;
    const ids = new Set(next.tabs.map((t) => t.id));
    const unseen = next.unseen.filter((id) => id !== shown && ids.has(id));
    if (unseen.length !== next.unseen.length) next = { ...next, unseen };
  }
  return settleWorking(settleSince(state, settleAttention(next)));
}

// An entry keeps its time while its state stays; a new or changed state takes the present.
function settleSince(prev: WorkspaceState, next: WorkspaceState): WorkspaceState {
  if (next.attention === prev.attention) return next;
  const now = Date.now();
  const since: Record<string, number> = {};
  for (const [k, mark] of Object.entries(next.attention)) {
    const kept = prev.attention[k] === mark ? prev.attentionSince[k] : undefined;
    since[k] = kept ?? now;
  }
  return { ...next, attentionSince: since };
}

function settleWorking(state: WorkspaceState): WorkspaceState {
  if (state.terminalWorking.length === 0) return state;
  const ids = new Set(state.tabs.map((t) => t.id));
  const kept = state.terminalWorking.filter((k) => ids.has(`pty:${k}`));
  return kept.length === state.terminalWorking.length ? state : { ...state, terminalWorking: kept };
}

const LIVE_REMOVAL_KEY = "peroun.liveRemoval";
export const LIVE_REMOVAL_CHOICES = [
  { value: "15", label: "15 minutes" },
  { value: "60", label: "1 hour" },
  { value: "240", label: "4 hours" },
  { value: "never", label: "Never" },
];
let removalUnsaved: string | null = null;
const removalListeners = new Set<() => void>();

/** Minutes a closed session stays in Live, or "never". A bad stored value means 60. */
export function liveRemoval(): string {
  let stored: string | null;
  try {
    stored = localStorage.getItem(LIVE_REMOVAL_KEY);
  } catch {
    stored = removalUnsaved;
  }
  const v = stored?.replace(/"/g, "") ?? "";
  return LIVE_REMOVAL_CHOICES.some((c) => c.value === v) ? v : "60";
}

export function setLiveRemoval(value: string): void {
  removalUnsaved = value;
  try {
    localStorage.setItem(LIVE_REMOVAL_KEY, value);
  } catch {}
  for (const l of removalListeners) l();
}

export function onLiveRemovalChange(fn: () => void): () => void {
  removalListeners.add(fn);
  return () => removalListeners.delete(fn);
}

const INIT_GIT_KEY = "peroun.initGit";
let initGitUnsaved: boolean | null = null;

/** Whether a session start may create a git repository in a folder that has none. */
export function initGit(): boolean {
  try {
    return localStorage.getItem(INIT_GIT_KEY) !== "false";
  } catch {
    return initGitUnsaved ?? true;
  }
}

export function setInitGit(on: boolean): void {
  initGitUnsaved = on;
  try {
    localStorage.setItem(INIT_GIT_KEY, on ? "true" : "false");
  } catch {}
}
