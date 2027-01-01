import {
  lazy,
  Suspense,
  useCallback,
  useEffect,
  useMemo,
  useReducer,
  useRef,
  useState,
  useSyncExternalStore,
} from "react";
import { type Agents, AgentsContext, withMarks } from "../agents/AgentBadge";
import { noteAuth } from "../agents/authSeen";
import { InterruptedLine, ListedSessionSlot } from "../agents/ListedSessionSlot";
import {
  type AgentInfo,
  type AgentState,
  agentClose,
  agentHistory,
  agentList,
  agentPrompt,
  agentSetEffort,
  agentSetModel,
  agentStart,
  agentsList,
  knownRepos,
  type LiveSession,
  onAgentEvent,
  openPath,
  profilesList,
  ptyClose,
  ptyList,
  ptyOpenResume,
  ptyOpenShell,
  type SessionRow,
  type ViewerFile,
  viewerClose,
  viewerOpen,
  viewerOpenDefault,
  viewerPick,
  worktreeCreate,
} from "../api";
import { ChangesSlot } from "../changes/ChangesSlot";
import { touchedFiles } from "../changes/touched";
import { ChatView } from "../chat/ChatView";
import { draftKeyOf, fillUnlessDraft } from "../chat/drafts";
import { Glyph } from "../chat/glyphs";
import { restartMode, startMode } from "../chat/modes";
import { forgetPlan, notePlan } from "../chat/planSeen";
import type { ChatAction, ChatState } from "../chat/reducer";
import { type ChatStore, createChatStore, type HistoryEntry } from "../chat/sessionStore";
import { ConfigViewSlot } from "../config/ConfigViewSlot";
import { ExplorerSlot } from "../explorer/ExplorerSlot";
import { type Action, shortcutLabel, useShortcuts } from "../keyboard";
import { QuickOpenSlot } from "../quickopen/QuickOpenSlot";
import { NOTICES_MAX } from "../releaseLimits";
import { SessionSidebar } from "../SessionSidebar";
import { StatusBar } from "../StatusBar";
import { SearchSlot } from "../search/SearchSlot";
import { releaseTerminal, TerminalTab } from "../TerminalTab";
import { Icon } from "../ui/icons";
import { lazyPart, whenIdle } from "../ui/lazyPart";
import {
  type OpenFile,
  OpenFileContext,
  type SessionLinks,
  SessionLinksContext,
} from "../viewer/openFile";
import { reviewAsk } from "../viewer/review/guards";
import { ViewerSlot } from "../viewer/ViewerSlot";
import type { View } from "./ActivityBar";
import { useActivityReport } from "./activityReport";
import type { Attention, AttentionInput } from "./attention";
import type { KeyContext } from "./closedTabs";
import { BrandMark, EmptyState, NodeStart, RecentSessions } from "./EmptyState";
import { ExtensionsSlot } from "./ExtensionsSlot";
import { focusInto } from "./focus";
import { LiveSessions, useClosedRemoval } from "./LiveSessions";
import * as mcpWatch from "./mcpWatch";
import type { Props as NewSessionProps, NewSessionValues } from "./NewSessionDialog";
import { cycle, type NeedYouEntry } from "./needYouCycle";
import { Pane } from "./Pane";
import { paneColumns } from "./panes/paneColumns";
import { SettingsSlot } from "./SettingsSlot";
import { Shell, type ShellHandle } from "./Shell";
import { displayName, sessionMarks, useSessionMarks } from "./session-menu/marks";
import { RestartContext } from "./session-menu/restartable";
import {
  canMoveHere,
  canSplit,
  chatTabOrder,
  domId,
  initGit,
  initialWorkspace,
  inside,
  isActivity,
  isSessionVisible,
  lastSegment,
  layoutOf,
  loadLayout,
  MAX_PANES,
  needingYou,
  reduce,
  saveLayout,
  stateFromEvent,
  type Tab,
  type TranscriptSource,
  tabOfKey,
  type ViewerMode,
  viewerEpoch,
  type Action as WorkspaceAction,
  type WorkspaceState,
} from "./store";
import { tabTitle } from "./TabStrip";
import { TranscriptPanel } from "./TranscriptPanel";
import type { DropTarget } from "./tabDrag";
import { TerminalOpener } from "./terminalOpener";
import { onNoticeAsked, type ShownAsk } from "./toast/signal";
import { useFocusedStatus } from "./useFocusedStatus";
import { useTabDrag } from "./useTabDrag";
import "./chat-actions.css";
import "./panes.css";

const PANE_ACTIONS: Partial<Record<Action, number>> = {
  focusPane1: 0,
  focusPane2: 1,
  focusPane3: 2,
  focusPane4: 3,
};

const pendingRequests = (s: ChatState) =>
  s.items.filter((i) => i.kind === "request" && i.status === "pending").length;

// Only these can change a mark; the rest, such as each text delta, skip the pending count.
const ATTENTION_KINDS = new Set<ChatAction["kind"]>([
  "permissionRequest",
  "questionRequest",
  "planRequest",
  "answered",
  "requestCancelled",
  "turnEnd",
  "error",
  "closed",
]);
const attentionInput = (a: ChatAction): AttentionInput | null =>
  ATTENTION_KINDS.has(a.kind) ? (a as AttentionInput) : null;

// The writing half of the marks store stays out of the initial bundle; writes run in order,
// and an unread mark still loading counts as unread.
const pendingUnread = new Set<string>();
let writes: Promise<unknown> = Promise.resolve();
const setUnread = (id: string, unread: boolean) => {
  if (unread) pendingUnread.add(id);
  const write = writes
    .then(() => import("./sessionMeta"))
    .then((m) => (unread ? m.markUnread(id) : m.markRead(id)))
    .catch(() => {})
    .finally(() => {
      if (writes === write) pendingUnread.clear();
    });
  writes = write;
};

const QuitDialog = lazy(() => import("./QuitDialog").then((m) => ({ default: m.QuitDialog })));

// A transcript tab restored from the layout, without the row it was opened from.
const transcriptRow = (t: { sessionId: string; title: string; cwd: string | null }) =>
  ({ id: t.sessionId, title: t.title, cwd: t.cwd, agentSessionId: t.sessionId }) as SessionRow;

// Its question or permission card when one waits, else its message box.
const focusNeedYou = (key: string) => {
  const panel = document.getElementById(`panel-${domId(`chat:${key}`)}`);
  const card = panel?.querySelector<HTMLElement>(
    ".question-card button, .permission-card button, .plan-card button",
  );
  (card ?? panel?.querySelector<HTMLElement>('textarea[aria-label="Message"]'))?.focus();
};

// Settings loads on demand, so the target may take a few frames to appear.
const scrollWhenShown = (id: string, frames = 60) => {
  const el = document.getElementById(id);
  if (el) el.scrollIntoView({ block: "start" });
  else if (frames > 0) requestAnimationFrame(() => scrollWhenShown(id, frames - 1));
};

const focusComposer = (key: string) =>
  document
    .getElementById(`panel-${domId(`chat:${key}`)}`)
    ?.querySelector<HTMLElement>('textarea[aria-label="Message"]')
    ?.focus();

const NewSessionDialog = lazyPart(
  () => import("./NewSessionDialog").then((m) => m.NewSessionDialog),
  ({ onError, onCancel }: NewSessionProps) => {
    useEffect(() => {
      onError("The new session dialog could not load");
      onCancel();
    });
    return null;
  },
);

const message = (e: unknown) => (e instanceof Error ? e.message : String(e));

function attempt<T>(f: () => Promise<T>): Promise<T> {
  try {
    return Promise.resolve(f());
  } catch (e) {
    return Promise.reject(e);
  }
}

type Announcement = { text: string; n: number };

// Only editors, which are lazy, mark files dirty, so the registry loads after the first paint.
let edits: typeof import("./edits") | null = null;
let watch = (_: typeof import("./edits")) => {};
// A failed chunk may fail again on every later import, so nothing counts on a retry.
const loadEdits = () =>
  import("./edits").then((m) => {
    edits = m;
    watch(m);
    return m;
  });
// Set once the dirty set loads; every editor needs it, so without it nothing is unsaved.
let lost = "";
// Notices and the badge wait for their module; neither is part of the first paint.
const notify = () => import("../notify");

const PaneDividers = lazyPart(() => import("./panes/PaneDividers").then((m) => m.default));
const NoticeSlot = lazyPart(() => import("./toast/NoticeSlot").then((m) => m.default));

const CloseConfirm = lazyPart(
  () => import("./UnsavedDialog").then((m) => m.CloseConfirm),
  ({ onCancel }: Parameters<typeof import("./UnsavedDialog").CloseConfirm>[0]) => {
    useEffect(() => onCancel());
    return null;
  },
);

type Unsaved = import("./edits").Unsaved;
type QuitAsk = import("./edits").QuitAsk;

type ViewerOpen = Extract<WorkspaceAction, { type: "openViewer" }>;

function ChatActions(props: {
  sessionKey: string;
  cwd: string;
  store: ChatStore;
  onChanges: () => void;
  onTerminal: () => void;
}) {
  const { sessionKey, cwd, store } = props;
  const subscribe = useCallback(
    (listener: () => void) => store.subscribe(sessionKey, listener),
    [store, sessionKey],
  );
  const items = useSyncExternalStore(subscribe, () => store.get(sessionKey).items);
  const count = useMemo(() => {
    const t = touchedFiles(items, cwd);
    return t.inside.length + t.outside.length;
  }, [items, cwd]);
  return (
    <span className="chat-actions">
      <button
        type="button"
        className="toolbar-button"
        aria-label={`Changes${count ? `, ${count} file${count > 1 ? "s" : ""}` : ""}`}
        onClick={props.onChanges}
      >
        <Glyph name="diff" />
        Changes
        {count > 0 && <span>{count}</span>}
      </button>
      <button
        type="button"
        className="toolbar-button"
        aria-label="Open a terminal in this folder"
        onClick={props.onTerminal}
      >
        <Icon name="terminal" />
        Terminal
      </button>
    </span>
  );
}

function moveAnnouncement(next: WorkspaceState, tabId: string, split: boolean): string | null {
  const at = next.panes.findIndex((p) => p.tabs.includes(tabId));
  const tab = next.tabs.find((t) => t.id === tabId);
  if (at < 0 || !tab) return null;
  const title = tabTitle(tab);
  if (split) return `Moved ${title} to a new pane ${at + 1}`;
  return `Moved ${title} to pane ${at + 1}, position ${next.panes[at].tabs.indexOf(tabId) + 1}`;
}

export function Workspace() {
  const [layout] = useState(loadLayout);
  const [state, dispatch] = useReducer(reduce, layout, initialWorkspace);
  const [dialogPane, setDialogPane] = useState<number | null>(null);
  const [confirm, setConfirm] = useState<{
    tabId: string;
    key: string;
    paneId: number;
    title: string;
  } | null>(null);
  const [profileNames, setProfileNames] = useState<Record<string, string>>({});
  const [branches, setBranches] = useState<Record<string, string>>({});
  const transcriptBranches = useRef(new Map<string, string>());
  const [restored, setRestored] = useState(false);
  const closing = useRef(new Set<string>());
  // Sessions in a turn, by key.
  const [busy, setBusy] = useState<ReadonlySet<string>>(() => new Set());
  // Agent events and card answers both pass here, so attention sees what the chat applied.
  const [chats] = useState((): ChatStore => {
    const inner = createChatStore();
    return {
      ...inner,
      dispatch(key, action, seq) {
        const before = inner.get(key);
        inner.dispatch(key, action, seq);
        const after = inner.get(key);
        if (before.running !== after.running)
          setBusy((b) => {
            const next = new Set(b);
            next[after.running ? "add" : "delete"](key);
            return next;
          });
        if (seq !== undefined && after === before) return;
        const input = attentionInput(action);
        if (!input || (input.kind === "closed" && closing.current.has(key))) return;
        dispatch({ type: "attention", key, input, pending: pendingRequests(after) });
      },
    };
  });
  const removeLive = useCallback(
    (keys: string[]) => dispatch({ type: "dismissLiveKeys", keys }),
    [],
  );
  useClosedRemoval(state.live, state.attention, removeLive);
  const lastState = useRef(new Map<string, AgentState>());
  const focused = useFocusedStatus(state, profileNames);
  const focus = useRef(state.focus);
  focus.current = state.focus;
  const shell = useRef<ShellHandle>(null);
  const [shownView, setShownView] = useState<View | null>(null);
  const [picked, setPicked] = useState<{ folder: string; at: string | null } | null>(null);
  const [quickOpen, setQuickOpen] = useState(false);
  const [recent, setRecent] = useState<string[]>([]);
  const [unsaved, setUnsaved] = useState<Unsaved | null>(null);
  const [quitAsk, setQuitAsk] = useState<QuitAsk | null>(null);
  const lastFolder = useRef<string | null>(null);
  const [repos, setRepos] = useState<string[] | null>(null);
  useEffect(() => {
    if (shownView !== "files" || repos) return;
    setRepos([]);
    knownRepos().then(setRepos, () => {});
  }, [shownView, repos]);
  const current = useRef(state);
  current.current = state;
  const panesRef = useRef<HTMLDivElement>(null);
  const [announcement, setAnnouncement] = useState<Announcement>({ text: "", n: 0 });
  const announce = useCallback(
    (text: string) => setAnnouncement((a) => ({ text, n: a.n + 1 })),
    [],
  );
  const [asks, setAsks] = useState<ShownAsk[]>([]);
  const askSeq = useRef(0);
  useEffect(
    () =>
      onNoticeAsked((n) => {
        askSeq.current += 1;
        const shown = { ...n, seq: askSeq.current };
        setAsks((a) => [...a, shown].slice(-NOTICES_MAX));
      }),
    [],
  );
  const refocusTab = useRef<string | null>(null);
  const closedKeys = useRef(new Set<string>());
  const problems = useSyncExternalStore(mcpWatch.subscribe, () => mcpWatch.problemCount());
  const opener = useRef({
    open(ptyId: string, title: string) {
      dispatch({ type: "addTerminal", ptyId, sessionId: "", title });
    },
    focus(ptyId: string) {
      dispatch({ type: "activate", tabId: `pty:${ptyId}` });
    },
    close(ptyId: string) {
      releaseTerminal(ptyId);
      ptyClose(ptyId).catch(() => {});
      dispatch({ type: "removeTab", tabId: `pty:${ptyId}` });
    },
  }).current;
  const openCommandTerminal = opener.open;

  // The next state is worked out here so the announcement names where the tab really landed.
  const moveTab = (action: Extract<WorkspaceAction, { type: "moveTab" | "splitWithTab" }>) => {
    const before = current.current;
    const next = reduce(before, action);
    if (next === before) return false;
    dispatch(action);
    const text = moveAnnouncement(next, action.tabId, action.type === "splitWithTab");
    if (text) announce(text);
    return true;
  };

  const dropTab = (tabId: string, target: DropTarget) => {
    const paneId = target.paneId;
    if (target.kind === "edge") moveTab({ type: "splitWithTab", tabId, paneId, side: target.side });
    else {
      const pane = current.current.panes.find((p) => p.id === paneId);
      const index =
        target.kind === "tab" ? target.index : (pane?.tabs.filter((t) => t !== tabId).length ?? 0);
      moveTab({ type: "moveTab", tabId, paneId, index });
    }
  };

  const { drag, onTabMouseDown } = useTabDrag({
    root: panesRef,
    panes: () => current.current.panes,
    canSplit: () => canSplit(current.current),
    onDrop: dropTab,
    onCancel: () => announce("Move cancelled"),
  });

  // Past either end of its strip the tab goes on to the neighbouring pane.
  const moveTabBy = (tabId: string, by: -1 | 1) => {
    const panes = current.current.panes;
    const at = panes.findIndex((p) => p.tabs.includes(tabId));
    if (at < 0) return;
    const here = panes[at];
    const index = here.tabs.indexOf(tabId) + by;
    const inside = index >= 0 && index < here.tabs.length;
    const over = inside ? here : panes[at + by];
    if (!over) return;
    const to = inside ? index : by < 0 ? over.tabs.length : 0;
    if (moveTab({ type: "moveTab", tabId, paneId: over.id, index: to })) refocusTab.current = tabId;
  };

  useEffect(() => whenIdle(() => void NewSessionDialog.preload()), []);
  useEffect(() => {
    let gone = false;
    const listening = new Promise<void>(whenIdle)
      .then(() => import("./terminalNotify"))
      .then(
        (m) => (gone ? () => {} : m.start(dispatch, () => current.current)),
        () => () => {},
      );
    return () => {
      gone = true;
      void listening.then((stop) => stop());
    };
  }, []);

  const composerFocus = useRef<string | null>(null);
  useEffect(() => {
    const key = composerFocus.current;
    if (!key || !state.tabs.some((t) => t.id === `chat:${key}`)) return;
    composerFocus.current = null;
    focusComposer(key);
  });

  useEffect(() => {
    const id = refocusTab.current;
    if (id === null) return;
    refocusTab.current = null;
    document.getElementById(`tab-${domId(id)}`)?.focus();
  });

  const fail = useCallback((paneId: number, e: unknown) => {
    dispatch({ type: "error", paneId, message: message(e) });
  }, []);

  // The tab opens its own id; the probe's id only names the file.
  const showFile = useCallback(
    (file: ViewerFile, o: Omit<ViewerOpen, "type" | "path">, paneId: number) => {
      const close = () => viewerClose(file.id).catch(() => {});
      if (file.kind === "other")
        return void attempt(() => viewerOpenDefault(file.id))
          .catch((e) => fail(paneId, e))
          .finally(close);
      const a: ViewerOpen = { type: "openViewer", path: file.path, ...o };
      // Where a file opens beside the others depends on the panes when it arrives.
      if (o.side)
        loadEdits().then(
          (m) => {
            for (const x of m.beside(current.current, a)) dispatch(x);
          },
          () => dispatch(a),
        );
      else dispatch(a);
      void close();
    },
    [fail],
  );

  useEffect(() => {
    let alive = true;
    let stop = () => {};
    whenIdle(() => {
      if (!alive) return;
      import("./outside").then(
        (m) => {
          if (!alive) return;
          stop = m.startOutsideOpen({
            show: (file) => showFile(file, { paneId: focus.current }, focus.current),
            notice: (text) => dispatch({ type: "error", paneId: focus.current, message: text }),
          });
        },
        () => {},
      );
    });
    return () => {
      alive = false;
      stop();
    };
  }, [showFile]);

  // One stable function per source tab, so links do not render again with every change.
  const openers = useRef(new Map<string, OpenFile>());
  const openerFor = (from: string): OpenFile => {
    let f = openers.current.get(from);
    if (!f) {
      f = (path, { pane, ...o } = {}) => {
        const s = current.current;
        const tab = s.tabs.find((t) => t.id === from);
        const asked = s.panes.find((p) => p.id === pane);
        if (asked) dispatch({ type: "focusPane", paneId: asked.id });
        const unknown = pane !== undefined && !asked;
        const paneId =
          asked?.id ??
          (unknown ? s.focus : (s.panes.find((p) => p.tabs.includes(from))?.id ?? s.focus));
        const cwd = o.cwd ?? (tab && "cwd" in tab ? tab.cwd : null) ?? undefined;
        // The tree, search and quick open place a file beside the tab in front.
        const afterTabId = asked
          ? (asked.active ?? from)
          : tab && !unknown
            ? from
            : (s.panes.find((p) => p.id === s.focus)?.active ?? from);
        attempt(() => viewerOpen(path)).then(
          (file) => showFile(file, { ...o, cwd, afterTabId }, paneId),
          (e) =>
            tab?.kind === "chat" || tab?.kind === "transcript"
              ? attempt(() => openPath(path)).catch((e2) => fail(paneId, e2))
              : fail(paneId, e),
        );
      };
      openers.current.set(from, f);
    }
    return f;
  };

  useEffect(() => {
    let alive = true;
    const paneId = focus.current;
    const failures: unknown[] = [];
    const settle = <T,>(p: Promise<T>, fallback: T) =>
      p.catch((e) => {
        failures.push(e);
        return fallback;
      });
    Promise.all([
      settle(
        attempt(() => agentList()),
        [],
      ),
      settle(
        attempt(() => ptyList()),
        [],
      ),
    ]).then(([sessions, ptys]) => {
      if (!alive) return;
      dispatch({ type: "restore", sessions, ptys, layout: failures.length ? null : layout });
      if (failures.length) fail(paneId, failures[0]);
      else setRestored(true);
      for (const s of sessions) {
        const requested: ChatAction[] =
          s.permissionMode === undefined ? [] : [{ kind: "modeRequested", mode: s.permissionMode }];
        const settle = () => {
          for (const a of requested) chats.dispatch(s.key, a);
          chats.settle(s.key, s.state);
        };
        if (s.state === "closed") settle();
        else
          attempt(() => agentHistory(s.key)).then((h) => {
            if (!Array.isArray(h)) return settle();
            chats.hydrate(s.key, h as HistoryEntry[], s.state, requested);
            const pending = pendingRequests(chats.get(s.key));
            dispatch({ type: "pendingRequests", key: s.key, pending });
          }, settle);
      }
    });
    return () => {
      alive = false;
    };
  }, [fail, chats, layout]);

  useEffect(() => {
    if (restored) saveLayout(layoutOf(state));
  }, [restored, state]);

  useEffect(() => {
    const focus = () => dispatch({ type: "windowFocus", focused: true });
    const blur = () => dispatch({ type: "windowFocus", focused: false });
    window.addEventListener("focus", focus);
    window.addEventListener("blur", blur);
    return () => {
      window.removeEventListener("focus", focus);
      window.removeEventListener("blur", blur);
    };
  }, []);

  const needYou = useMemo(() => needingYou(state), [state]);
  const badge = useRef(0);
  useEffect(() => {
    if (badge.current === needYou.length) return;
    badge.current = needYou.length;
    const n = needYou.length;
    notify().then(
      (m) => m.setBadge(n),
      () => {},
    );
  }, [needYou.length]);

  // Needs you first, in Live sessions order, then the finished ones; the cycle picks the order.
  const needYouEntries = (): NeedYouEntry[] => {
    const s = current.current;
    const since = (key: string) => s.attentionSince[key] ?? 0;
    const finished = Object.keys(s.attention).filter((k) => s.attention[k] === "finished");
    return [
      ...needingYou(s).map((key) => ({ key, kind: "needsYou" as const, since: since(key) })),
      ...finished.map((key) => ({ key, kind: "finished" as const, since: since(key) })),
    ];
  };
  const needYouFocus = useRef<string | null>(null);
  useEffect(() => {
    const key = needYouFocus.current;
    if (!key || !current.current.tabs.some((t) => t.id === `chat:${key}`)) return;
    needYouFocus.current = null;
    focusNeedYou(key);
  });
  const cycleNeedYou = (dir: 1 | -1) => {
    const key = cycle(dir, needYouEntries(), Date.now());
    if (!key) return;
    const tabId = tabOfKey(key);
    if (!current.current.tabs.some((t) => t.id === tabId)) return;
    const shown = current.current.panes.some(
      (p) => p.id === current.current.focus && p.active === tabId,
    );
    dispatch({ type: "activate", tabId });
    if (tabId.startsWith("pty:")) {
      requestAnimationFrame(() => document.getElementById(`tab-${domId(tabId)}`)?.focus());
    } else if (shown) focusNeedYou(key);
    else needYouFocus.current = key;
  };
  const showAwake = () => {
    shell.current?.showView("settings");
    void import("./SettingsView")
      .then((m) => m.unfoldSetting("sessions"))
      .then(() => scrollWhenShown("keep-awake"))
      .catch(() => {});
  };

  const loadProfileNames = useCallback(() => {
    attempt(() => profilesList()).then(
      (list) => setProfileNames(Object.fromEntries(list.map((p) => [p.id, p.name]))),
      () => {},
    );
  }, []);

  useEffect(() => loadProfileNames(), [loadProfileNames]);

  const [agentInfos, setAgentInfos] = useState<readonly AgentInfo[]>([]);
  const inSettings = shownView === "settings";
  // Settings → Agents may have changed them.
  useEffect(() => {
    if (!inSettings)
      attempt(() => agentsList()).then(
        (l) => Array.isArray(l?.agents) && setAgentInfos(l.agents),
        () => {},
      );
  }, [inSettings]);
  const agents = useMemo<Agents>(
    () => ({
      list: agentInfos,
      of: (id) =>
        state.live.find((l) => l.key === id || l.agentSessionId === id)?.agentId ?? undefined,
    }),
    [agentInfos, state.live],
  );

  useEffect(() => {
    try {
      return onAgentEvent((p) => {
        const s = current.current;
        const session = s.chatSessions[p.sessionKey] ?? s.live.find((l) => l.key === p.sessionKey);
        if (session?.agentId) noteAuth(session.agentId, p.event);
        notePlan(p.sessionKey, p.event);
        const next = stateFromEvent(p.event);
        if (next) {
          lastState.current.set(p.sessionKey, next);
          dispatch({ type: "liveState", key: p.sessionKey, state: next });
        }
        if (isActivity(p.event)) dispatch({ type: "activity", key: p.sessionKey });
        if (p.event.kind === "ready") {
          const agentSessionId = p.event.agentSessionId;
          dispatch({ type: "agentSession", key: p.sessionKey, agentSessionId });
          closedKeys.current.delete(p.sessionKey);
          mcpWatch.setFromReady(p.sessionKey, p.event.cwd, p.event.mcpServers);
        }
        if (p.event.kind === "closed") {
          closedKeys.current.add(p.sessionKey);
          mcpWatch.dropSession(p.sessionKey);
          forgetPlan(p.sessionKey);
        }
        if (p.event.kind === "turnEnd" && session?.cwd)
          dispatch({ type: "turnEnded", cwd: session.cwd });
        acted.current.set(p.sessionKey, ++actions.current);
        chats.dispatch(p.sessionKey, p.event, p.seq);
      });
    } catch {
      return undefined;
    }
  }, [chats]);

  const sessionFor = (key: string) =>
    state.chatSessions[key] ?? state.live.find((l) => l.key === key);

  // Links from a viewer tab to the sessions: they read the latest state through the refs.
  const acted = useRef(new Map<string, number>());
  const actions = useRef(0);
  const linkers = useRef(new Map<string, SessionLinks>());
  const links = useRef({
    send: (_key: string, _text: string) => {},
    review: (_tabId: string, _path: string) => [] as ReturnType<SessionLinks["reviewSessions"]>,
  });
  links.current.send = (key, text) => {
    const draft = chats.draft(key);
    chats.setDraft(key, draft ? `${draft}\n\n${text}` : text);
    const id = `chat:${key}`;
    if (id === front) return focusComposer(key);
    composerFocus.current = key;
    const session = sessionFor(key);
    if (tabsById.has(id)) dispatch({ type: "activate", tabId: id });
    else if (session) dispatch({ type: "addChat", session });
  };
  links.current.review = (tabId, path) => {
    const tab = tabsById.get(tabId);
    const own = tab && "cwd" in tab ? tab.cwd : null;
    const rank = (cwd: string, key: string) =>
      cwd === own ? Number.MAX_SAFE_INTEGER : (acted.current.get(key) ?? 0);
    return state.live
      .filter((l) => l.state !== "closed" && inside(l.cwd, path))
      .sort((a, b) => rank(b.cwd, b.key) - rank(a.cwd, a.key))
      .map((l) => ({
        key: l.key,
        title: chatTitle(tabsById.get(`chat:${l.key}`)) ?? lastSegment(l.cwd),
        agentName: agents.list.find((a) => a.id === l.agentId)?.name ?? l.agentId ?? "",
        cwd: l.cwd,
      }));
  };
  const chatTitle = (t: Tab | undefined) => (t?.kind === "chat" ? t.title : null);
  const linksFor = (tabId: string) => {
    let l = linkers.current.get(tabId);
    if (!l) {
      l = {
        sendToSession: (key, text) => links.current.send(key, text),
        reviewSessions: (path) => links.current.review(tabId, path),
      };
      linkers.current.set(tabId, l);
    }
    return l;
  };

  const profileNameFor = (key: string): string | undefined => {
    const id = sessionFor(key)?.profileId;
    return id && id !== "inherit" ? profileNames[id] : undefined;
  };

  const rememberBranch = (key: string, branch: string | null | undefined) => {
    if (branch) setBranches((b) => ({ ...b, [key]: branch }));
  };

  const startSession = async (paneId: number, v: NewSessionValues) => {
    try {
      let cwd = v.repo;
      let branch: string | null = null;
      if (v.worktree) {
        const made = await worktreeCreate(v.repo, {
          description: v.worktree.description,
          ...(v.worktree.ticket ? { ticket: v.worktree.ticket } : {}),
        });
        cwd = made.path;
        branch = made.branch;
      }
      const { agentId } = v;
      const inherit = v.profileId === "inherit";
      const mode = startMode(v.permissionMode);
      const key = await agentStart({
        cwd,
        ...(mode ? { permissionMode: mode } : {}),
        ...(inherit ? {} : { profileId: v.profileId }),
        ...(agentId ? { agentId } : {}),
        initGit: initGit(),
      });
      chats.dispatch(key, { kind: "modeRequested", mode: mode ?? null });
      chats.settle(key);
      rememberBranch(key, branch);
      dispatch({
        type: "addChat",
        paneId,
        session: {
          key,
          cwd,
          resumeId: null,
          agentSessionId: null,
          profileId: inherit ? null : v.profileId,
          permissionMode: mode ?? null,
          state: lastState.current.get(key) ?? "starting",
          agentId,
        },
      });
    } catch (e) {
      fail(paneId, e);
    }
  };

  // The record's connection, else the row's own unless it is the owner's settings.
  const connectionOf = (row: SessionRow | undefined, profileId?: string | null) =>
    profileId ?? (row?.connection && row.connection !== "inherit" ? row.connection : undefined);
  const fillAfter = (
    agentId: string | undefined,
    cwd: string | null,
    id: string,
    fill?: string,
  ) => {
    const key = draftKeyOf({ agent: agentId ?? "claude-code", folder: cwd, id });
    if (fill !== undefined && key) fillUnlessDraft(key, fill);
  };

  const resume = async (
    sessionId: string,
    cwd: string | null,
    paneId: number,
    agentId?: string,
    profileId?: string,
  ) => {
    if (!cwd) throw new Error("This session has no working directory to continue in");
    const mode = agentId ? undefined : startMode();
    const key = await agentStart({
      cwd,
      resumeId: sessionId,
      ...(mode ? { permissionMode: mode } : {}),
      ...(profileId ? { profileId } : {}),
      ...(agentId ? { agentId } : {}),
      initGit: !agentId && initGit(),
    });
    chats.dispatch(key, { kind: "modeRequested", mode: mode ?? null });
    chats.settle(key);
    rememberBranch(key, transcriptBranches.current.get(sessionId));
    dispatch({
      type: "addChat",
      paneId,
      session: {
        key,
        cwd,
        resumeId: sessionId,
        agentSessionId: null,
        profileId: profileId ?? null,
        permissionMode: mode ?? null,
        state: lastState.current.get(key) ?? "starting",
        agentId,
      },
    });
  };
  const continueInChat = (
    sessionId: string,
    cwd: string | null,
    paneId: number,
    fill?: string,
    profileId?: string | null,
  ) =>
    resume(
      sessionId,
      cwd,
      paneId,
      undefined,
      connectionOf(openedRows.current.get(sessionId), profileId),
    )
      .then(() => fillAfter(undefined, cwd, sessionId, fill))
      .catch((e) => fail(paneId, e));

  // A tab that already runs the agent's session is focused rather than started again.
  const resumeListed = (
    row: SessionRow,
    paneId: number,
    fill?: string,
    profileId?: string | null,
  ) => {
    const id = row.agentSessionId;
    if (!id) return Promise.reject(new Error("This session has no agent session id"));
    const open = state.live.find(
      (l) =>
        l.state !== "closed" &&
        l.agentId === row.agent &&
        (l.agentSessionId === id || l.resumeId === id) &&
        tabsById.has(`chat:${l.key}`),
    );
    const started = open
      ? Promise.resolve(openLive(open.key))
      : resume(id, row.cwd, paneId, row.agent, connectionOf(row, profileId));
    return started.then(() => fillAfter(row.agent, row.cwd, id, fill));
  };

  const draftKeyFor = (key: string, cwd: string) => {
    const live = sessionFor(key);
    const id = live?.agentSessionId ?? live?.resumeId ?? null;
    return (
      draftKeyOf({ agent: live?.agentId ?? "claude-code", folder: cwd, id, liveKey: key }) ??
      undefined
    );
  };

  const restartFor = (key: string, paneId: number): ((texts?: string[]) => void) | undefined => {
    const live = sessionFor(key);
    const resumeId = live?.agentSessionId ?? live?.resumeId;
    if (!live || !resumeId) return undefined;
    return startFrom(key, paneId, resumeId);
  };

  // After a first sign-in the agent kept the first message in a session it never answered, so a
  // new session takes it; the old one stays listed.
  const startAgainFor = (key: string, paneId: number): ((texts?: string[]) => void) | undefined =>
    sessionFor(key) ? startFrom(key, paneId, null) : undefined;

  const startFrom =
    (key: string, paneId: number, resumeId: string | null) =>
    (texts: string[] = []) => {
      const live = sessionFor(key);
      if (!live) return;
      // A restart carries on as the session was, so it never widens permissions.
      const old = chats.get(key);
      const requestedMode =
        old.requestedMode !== undefined ? old.requestedMode : (live.permissionMode ?? null);
      const { agentId } = live;
      const mode = agentId ? undefined : restartMode({ ...old, requestedMode });
      attempt(() =>
        agentStart({
          cwd: live.cwd,
          ...(resumeId ? { resumeId } : {}),
          ...(mode ? { permissionMode: mode } : {}),
          ...(live.profileId ? { profileId: live.profileId } : {}),
          ...(agentId ? { agentId } : {}),
          initGit: initGit(),
        }),
      ).then(
        (next) => {
          chats.settle(next);
          chats.carry(key, next, resumeId ? "Session restarted" : "New session started", !resumeId);
          if (texts.length > 0) chats.dispatch(next, { kind: "returnedTaken" });
          if (!resumeId && live.state !== "closed") {
            closing.current.add(key);
            void agentClose(key).catch(() => {});
          }
          chats.dispatch(next, { kind: "modeRequested", mode: mode ?? null });
          rememberBranch(next, branches[key]);
          dispatch({
            type: "replaceChat",
            oldKey: key,
            session: {
              key: next,
              cwd: live.cwd,
              resumeId,
              agentSessionId: null,
              profileId: live.profileId,
              permissionMode: mode ?? null,
              state: lastState.current.get(next) ?? "starting",
              agentId,
            },
          });
          // The picker shows what the agent reports, so a choice it refuses needs no message.
          attempt(async () => {
            if (old.model) await agentSetModel(next, old.model);
            if (old.effort) await agentSetEffort(next, old.effort);
            for (const text of texts) await agentPrompt(next, text);
          }).catch(() => {});
        },
        (e) => fail(paneId, e),
      );
    };

  const openTerminal = (sessionId: string) => {
    if (!sessionId) return;
    const paneId = state.focus;
    ptyOpenResume(sessionId, { cols: 120, rows: 30 }).then(
      (ptyId) => dispatch({ type: "addTerminal", ptyId, sessionId }),
      (e) => fail(paneId, e),
    );
  };

  // Unsaved text moves first, so an editor that unmounts with its tab parks under the new path.
  const retarget = (from: string, to: string, tab?: string) =>
    void loadEdits()
      .then((m) => m.move(from, to))
      .catch(() => {})
      .then(() => dispatch({ type: "retargetViewer", from, to, tab }));

  const openShell = (cwd: string | null) => {
    const paneId = focus.current;
    attempt(() => ptyOpenShell(cwd, { cols: 120, rows: 30 })).then(
      (ptyId) =>
        dispatch({
          type: "addTerminal",
          ptyId,
          sessionId: "",
          title: cwd ? `Terminal — ${lastSegment(cwd)}` : "Terminal",
          cwd,
        }),
      (e) => fail(paneId, e),
    );
  };

  const openForked = (from: string, session: LiveSession, draft: string) => {
    chats.dispatch(session.key, { kind: "modeRequested", mode: session.permissionMode ?? null });
    chats.settle(session.key, session.state);
    chats.setDraft(session.key, draft);
    composerFocus.current = session.key;
    dispatch({ type: "addChat", session, afterTabId: `chat:${from}` });
  };

  const remember = (tab: Tab) => {
    const t = tabsById.get(tab.id) ?? tab;
    const id = idOf(t);
    if (t.kind !== "terminal") withKeys((m) => m.remember(t, id));
  };

  const closeNow = (tab: Tab) => {
    remember(tab);
    dispatch({ type: "removeTab", tabId: tab.id });
    if (tab.kind === "viewer") edits?.drop(tab.path);
  };

  // Without the guards, a dirty editor's tab stays open.
  const guard = (tabs: (Tab | undefined)[], done: (asked?: Tab[]) => void) =>
    edits
      ? edits.guard(tabs, done, setUnsaved)
      : void loadEdits().then(
          (m) => m.guard(tabs, done, setUnsaved),
          () =>
            import("../editor/dirty").then(
              (d) => d.closeUnguarded(tabs, done, (why) => fail(state.focus, why)),
              () => done(),
            ),
        );

  // The pane's tabs move to its neighbour, except those the guard asked about.
  const closePane = (pane: { id: number; tabs: string[] }) =>
    guard(
      pane.tabs.map((id) => tabsById.get(id)),
      (asked = []) => {
        for (const t of asked) closeNow(t);
        dispatch({ type: "closePane", paneId: pane.id });
      },
    );

  useEffect(() => {
    let stop: (() => void) | null = null;
    watch = (m) => {
      stop ??= m.watchEdits(setUnsaved, setQuitAsk);
    };
    const say = (why: string) => fail(current.current.focus, why);
    // Without the guards a quit is refused, and the line says which text it keeps.
    const quits = import("../editor/dirty").then(
      (d) => {
        lost = d.LOST;
        loadEdits().catch(() => say(lost));
        return d.onQuitRefused(say);
      },
      () => () => {},
    );
    return () => {
      stop?.();
      stop = () => {};
      void quits.then((off) => off());
    };
  }, [fail]);

  const requestClose = (tab: Tab, paneId: number) => {
    if (tab.kind === "viewer") {
      const go = () => guard([tab], () => closeNow(tab));
      const ask = reviewAsk(tab.path);
      return ask ? void ask().then((yes) => yes && go(), go) : go();
    }
    if (tab.kind === "terminal") {
      releaseTerminal(tab.ptyId);
      ptyClose(tab.ptyId).catch((e) => fail(paneId, e));
    } else if (tab.kind === "chat") {
      const live = state.live.find((l) => l.key === tab.key);
      if (live && live.state !== "closed") {
        setConfirm({ tabId: tab.id, key: tab.key, paneId, title: tab.title });
        return;
      }
      // Closing the tab discards the unsent text; a crash keeps it for a restart.
      chats.setDraft(tab.key, "");
    }
    closeNow(tab);
  };

  const confirmClose = () => {
    if (!confirm) return;
    const { tabId, key, paneId } = confirm;
    const tab = tabsById.get(tabId);
    setConfirm(null);
    closing.current.add(key);
    agentClose(key).then(
      () => {
        if (tab) remember(tab);
        dispatch({ type: "liveState", key, state: "closed" });
        chats.setDraft(key, "");
        dispatch({ type: "removeTab", tabId });
      },
      (e) => {
        closing.current.delete(key);
        fail(paneId, e);
      },
    );
  };

  const openLive = (key: string) => dispatch({ type: "activate", tabId: `chat:${key}` });
  // Closes an open session through the core, keeping its tab, and resumes it there.
  const restartLive = (key: string) => {
    const paneId = state.panes.find((p) => p.tabs.includes(`chat:${key}`))?.id ?? state.focus;
    const again = restartFor(key, paneId);
    if (!again) return;
    closing.current.add(key);
    agentClose(key).then(
      () => {
        dispatch({ type: "liveState", key, state: "closed" });
        again();
      },
      (e) => {
        closing.current.delete(key);
        fail(paneId, e);
      },
    );
  };
  const restartable = (id: string) => {
    const l = state.live.find((s) => s.agentSessionId === id && s.state !== "closed" && !s.agentId);
    return l && { key: l.key, busy: busy.has(l.key) };
  };

  const openTranscript = (session: TranscriptSource & { gitBranch?: string | null }) => {
    if (session.gitBranch) transcriptBranches.current.set(session.id, session.gitBranch);
    dispatch({ type: "openTranscript", session });
  };

  // Another agent's listed session has no transcript here; its tab shows the resume panel.
  const listedRows = useRef(new Map<string, SessionRow>());
  const openedRows = useRef(new Map<string, SessionRow>());
  const openRow = (row: SessionRow) => {
    openedRows.current.set(row.id, row);
    if (!row.listed) return openTranscript(row);
    listedRows.current.set(row.id, row);
    openTranscript({ ...row, title: withMarks(row.title) });
  };

  const tabsById = useMemo(() => new Map(state.tabs.map((t) => [t.id, t])), [state.tabs]);
  useSessionMarks();
  const idOf = (t: Tab | undefined) =>
    t?.kind === "chat"
      ? sessionFor(t.key)?.agentSessionId
      : t?.kind === "transcript"
        ? t.sessionId
        : null;
  // A Changes tab takes its session's name, so two sessions in one folder can be told apart.
  const named = (t: Tab): Tab => {
    const chat = t.kind === "changes" && tabsById.get(`chat:${t.key}`);
    return t.kind === "chat" || t.kind === "transcript"
      ? { ...t, title: displayName(idOf(t), t.title) }
      : chat
        ? { ...t, title: `Changes — ${tabTitle(named(chat))}` }
        : t;
  };
  const nameOf = (key: string) => {
    const t = tabsById.get(key) ?? tabsById.get(tabOfKey(key)) ?? tabsById.get(`pty:${key}`);
    return t ? tabTitle(named(t)) : key;
  };
  useActivityReport(state, nameOf);
  const front = state.panes.find((p) => p.id === state.focus)?.active ?? "";
  const lastChat = useRef("");
  useEffect(() => {
    if (front.startsWith("chat:")) lastChat.current = front;
  }, [front]);
  const seenId = state.windowFocused && idOf(tabsById.get(front));
  useEffect(() => {
    if (seenId && (sessionMarks(seenId)?.unread || pendingUnread.has(seenId)))
      setUnread(seenId, false);
  }, [seenId]);
  const notified = useRef<Record<string, Attention>>({});
  useEffect(() => {
    for (const [key, mark] of Object.entries(state.attention)) {
      if (notified.current[key] === mark) continue;
      const tab = state.tabs.find((t) => t.id === `chat:${key}`);
      if (tab?.kind !== "chat") continue;
      const visible = isSessionVisible(state, key);
      const id = state.chatSessions[key]?.agentSessionId;
      const title = displayName(id, tab.title);
      notify().then(
        (m) => m.notifyAttention(title, mark, visible, key),
        () => {},
      );
      // A transcript of the session in front counts as in view too.
      const seen = (visible && state.windowFocused) || id === seenId;
      if (id && mark !== "needsYou" && !seen) setUnread(id, true);
    }
    notified.current = state.attention;
  }, [state, seenId]);
  const liveStates = useMemo(() => {
    const out: Record<string, "needsYou" | "running"> = {};
    for (const l of state.live) {
      const busy = l.state === "running" || l.state === "waiting";
      const s = state.attention[l.key] === "needsYou" ? "needsYou" : busy && "running";
      if (l.agentSessionId && s) out[l.agentSessionId] = s;
    }
    return out;
  }, [state.live, state.attention]);

  const withKeys = (f: (m: typeof import("./closedTabs"), c: KeyContext) => void) => {
    const c: KeyContext = {
      state,
      dispatch,
      front,
      last: lastChat.current,
      closed: closedKeys.current,
      closing: closing.current,
      resume: continueInChat,
    };
    void import("./closedTabs").then((m) => f(m, c)).catch((e) => fail(state.focus, e));
  };
  const unseen = useMemo(() => new Set(state.unseen), [state.unseen]);
  const appEmpty = state.panes.length === 1 && state.panes[0].tabs.length === 0;
  const nothingOpen = state.live.length === 0 && state.tabs.every((t) => t.kind === "start");

  const runShortcut = (action: Action) => {
    // A dialog left open in a hidden tab does not hold the keys.
    if (
      dialogPane !== null ||
      confirm ||
      document.querySelector('[aria-modal="true"]:not([hidden] *)')
    )
      return;
    const pane = state.panes.find((p) => p.id === state.focus);
    const index = PANE_ACTIONS[action];
    if (index !== undefined) {
      const target = state.panes[index];
      if (!target) return;
      dispatch({ type: "focusPane", paneId: target.id });
      focusInto(`Pane ${index + 1}`);
      return;
    }
    switch (action) {
      case "newSession":
        setDialogPane(state.focus);
        return;
      case "focusSearch":
        shell.current?.focusSearch();
        return;
      case "toggleSidebar":
        shell.current?.toggleSidebar();
        return;
      case "split":
        if (state.panes.length < MAX_PANES) dispatch({ type: "split" });
        return;
      case "nextNeedsYou":
      case "previousNeedsYou":
        return cycleNeedYou(action === "nextNeedsYou" ? 1 : -1);
      case "nextSession":
      case "previousSession":
        return withKeys((m, c) => {
          refocusTab.current = m.cycleSession(c, action === "nextSession" ? 1 : -1) ?? null;
        });
      case "reopenTab":
        return withKeys((m, c) => m.reopenTab(c));
      case "focusMessage": {
        const t = tabsById.get(lastChat.current) ?? tabsById.get(chatTabOrder(state)[0]);
        if (t?.kind !== "chat") return;
        if (t.id === front) return focusComposer(t.key);
        composerFocus.current = t.key;
        dispatch({ type: "activate", tabId: t.id });
        return;
      }
      case "newTerminal": {
        const t = tabsById.get(front);
        openShell(t?.kind === "chat" ? t.cwd : null);
        return;
      }
      case "openFile": {
        const paneId = state.focus;
        attempt(() => viewerPick()).then(
          (file) => file && showFile(file, { paneId }, paneId),
          (e) => fail(paneId, e),
        );
        return;
      }
      case "closeTab": {
        if (!pane) return;
        const tab = pane.active ? tabsById.get(pane.active) : undefined;
        if (tab) requestClose(tab, pane.id);
        else if (state.panes.length > 1) closePane(pane);
        return;
      }
      case "saveAs": {
        const t = tabsById.get(front);
        if (t?.kind === "viewer") void loadEdits().then((m) => m.saveAs(t.path));
        return;
      }
      case "save":
      case "saveAll": {
        const t = tabsById.get(front);
        const path = action === "saveAll" ? null : t?.kind === "viewer" ? t.path : "";
        return void loadEdits().then(
          (m) => m.save(path),
          () => fail(state.focus, lost),
        );
      }
      case "quickOpen":
        setQuickOpen(true);
        return;
      case "showFiles":
      case "showSearch":
        shell.current?.showView(action === "showFiles" ? "files" : "search");
        return;
    }
  };
  useShortcuts(runShortcut);

  const modeSetters = useRef(new Map<string, (mode: ViewerMode, line?: number) => void>());
  const modeFor = (tabId: string) => {
    let f = modeSetters.current.get(tabId);
    if (!f) {
      f = (mode, line) => dispatch({ type: "setViewerMode", tabId, mode, line });
      modeSetters.current.set(tabId, f);
    }
    return f;
  };

  useEffect(() => {
    for (const map of [openers.current, modeSetters.current, linkers.current])
      for (const id of map.keys()) if (!tabsById.has(id)) map.delete(id);
  }, [tabsById]);

  const busyFolders = [...busy].flatMap((key) => sessionFor(key)?.cwd ?? []);

  const renderPanel = (t: Tab, paneId: number) => (
    <OpenFileContext.Provider value={openerFor(t.id)}>
      <SessionLinksContext.Provider value={linksFor(t.id)}>
        {panel(t, paneId)}
      </SessionLinksContext.Provider>
    </OpenFileContext.Provider>
  );

  const panel = (t: Tab, paneId: number) => {
    switch (t.kind) {
      case "start":
        return (
          <div className="start-panel">
            {nothingOpen && <BrandMark />}
            <h2 className="start-title">{nothingOpen ? "No sessions open" : "Start"}</h2>
            <NodeStart />
            <p className="panel-hint">Choose a session in the sidebar to read it here.</p>
            <RecentSessions onOpen={openRow} />
          </div>
        );
      case "transcript": {
        const listed = listedRows.current.get(t.sessionId);
        if (listed) {
          return (
            <ListedSessionSlot
              row={listed}
              onResume={(profileId) => resumeListed(listed, paneId, undefined, profileId)}
              onResumeAndFill={(text, profileId) => resumeListed(listed, paneId, text, profileId)}
            />
          );
        }
        const row = openedRows.current.get(t.sessionId) ?? transcriptRow(t);
        return (
          <>
            <Suspense>
              <InterruptedLine
                row={row}
                canResume
                onResume={(profileId) =>
                  void continueInChat(t.sessionId, t.cwd, paneId, undefined, profileId)
                }
                onResumeAndFill={(text, profileId) =>
                  void continueInChat(t.sessionId, t.cwd, paneId, text, profileId)
                }
              />
            </Suspense>
            <TranscriptPanel
              sessionId={t.sessionId}
              onOpenTerminal={openTerminal}
              onContinue={(id) => void continueInChat(id, t.cwd, paneId)}
              onError={(e) => fail(paneId, e)}
            />
          </>
        );
      }
      case "chat":
        return (
          <ChatView
            sessionKey={t.key}
            title={t.title}
            cwd={t.cwd}
            profileName={profileNameFor(t.key)}
            branch={branches[t.key]}
            store={chats}
            onRestart={restartFor(t.key, paneId)}
            onStartAgain={startAgainFor(t.key, paneId)}
            onForked={(session, draft) => openForked(t.key, session, draft)}
            agentId={sessionFor(t.key)?.agentId}
            profileId={sessionFor(t.key)?.profileId}
            draftKey={draftKeyFor(t.key, t.cwd)}
            actions={
              <ChatActions
                sessionKey={t.key}
                cwd={t.cwd}
                store={chats}
                onChanges={() => dispatch({ type: "openChanges", key: t.key, cwd: t.cwd })}
                onTerminal={() => openShell(t.cwd)}
              />
            }
          />
        );
      case "changes":
        return (
          <ChangesSlot
            sessionKey={t.key}
            cwd={t.cwd}
            onOpenTerminal={openShell}
            store={chats}
            visible={state.panes.some((p) => p.active === t.id)}
          />
        );
      case "terminal":
        return <TerminalTab ptyId={t.ptyId} exited={t.exited} />;
      case "viewer":
        return (
          <ViewerSlot
            path={t.path}
            line={t.line}
            column={t.column}
            mode={t.mode}
            opened={t.opened}
            cwd={t.cwd}
            visible={state.panes.some((p) => p.active === t.id)}
            epoch={viewerEpoch(state, t)}
            openFile={openerFor(t.id)}
            agentBusy={busyFolders.some((f) => inside(f, t.path))}
            config={t.config}
            onMode={modeFor(t.id)}
            onRetargetTab={(from, to) => retarget(from, to, t.id)}
          />
        );
    }
  };

  const active = tabsById.get(front);
  const sessionFolders = state.live.filter((l) => l.state !== "closed").map((l) => l.cwd);
  // A viewer tab opened without a folder takes the deepest session folder holding its file.
  const tabFolder =
    active?.kind === "viewer"
      ? (active.cwd ??
        sessionFolders.filter((f) => inside(f, active.path)).sort((a, b) => b.length - a.length)[0])
      : active && "cwd" in active
        ? active.cwd
        : null;
  const shownFolder = tabFolder || lastFolder.current;
  lastFolder.current = shownFolder;
  const folder = picked && picked.at === shownFolder ? picked.folder : shownFolder;
  const folders = [...new Set([...(repos ?? []), ...sessionFolders])];

  const view = (
    <Shell
      ref={shell}
      onView={setShownView}
      files={
        <ExplorerSlot
          folder={folder}
          folders={folders}
          onFolder={(f) => setPicked({ folder: f, at: shownFolder })}
          openFile={openerFor("files")}
          onRetarget={retarget}
          epoch={folder ? (state.viewerEpochs[folder] ?? 0) : 0}
          visible={shownView === "files"}
        />
      }
      search={
        <SearchSlot
          folder={shownFolder}
          openFile={openerFor("search")}
          visible={shownView === "search"}
        />
      }
      sessionActions={
        appEmpty ? null : (
          <button
            type="button"
            className="sidebar-action"
            title={`New session (${shortcutLabel("newSession")})`}
            onClick={() => setDialogPane(state.focus)}
          >
            <Icon name="plus" />
            New session
          </button>
        )
      }
      sessions={
        <>
          <RestartContext.Provider value={restartable}>
            <LiveSessions
              sessions={state.live}
              attention={state.attention}
              onOpen={openLive}
              onDismiss={(key) => dispatch({ type: "dismissLive", key })}
              onRestart={restartLive}
              onClearClosed={() =>
                removeLive(
                  state.live
                    .filter((l) => l.state === "closed" && state.attention[l.key] !== "failed")
                    .map((l) => l.key),
                )
              }
            />
          </RestartContext.Provider>
          <SessionSidebar
            onSelectRow={openRow}
            empty={<EmptyState variant="history" />}
            liveStates={liveStates}
          />
        </>
      }
      settings={<SettingsSlot onProfilesChanged={loadProfileNames} />}
      config={
        <ConfigViewSlot
          folders={folders.map((path) => ({ path, label: lastSegment(path) }))}
          visible={shownView === "config"}
          openEditor={(path) => openerFor("config")(path, { edit: true, config: true })}
        />
      }
      extensions={
        <ExtensionsSlot
          onOpenTerminal={openCommandTerminal}
          onLiveStatus={(key, servers) => {
            if (!closedKeys.current.has(key))
              mcpWatch.setFromStatus(key, sessionFor(key)?.cwd ?? "", servers);
          }}
        />
      }
      problems={problems}
      status={
        <StatusBar
          {...focused}
          needYou={needYou.length}
          onCycleNeedYou={cycleNeedYou}
          onShowAwake={showAwake}
        />
      }
    >
      <main>
        <div className="tabs">
          <button
            type="button"
            className="toolbar-button"
            disabled={state.panes.length >= MAX_PANES}
            title={`Split (${shortcutLabel("split")})`}
            onClick={() => dispatch({ type: "split" })}
          >
            <Icon name="split" />
            Split
          </button>
        </div>
        <div
          ref={panesRef}
          className="panes"
          data-count={state.panes.length}
          data-tab-drag={drag ? "" : undefined}
          style={{ gridTemplateColumns: paneColumns(state.panes.map((p) => p.size)) }}
        >
          {state.panes.map((pane, i) => (
            <Pane
              key={pane.id}
              pane={pane}
              index={i}
              focused={pane.id === state.focus}
              closable={state.panes.length > 1}
              tabs={pane.tabs.flatMap((id) => {
                const t = tabsById.get(id);
                return t ? [named(t)] : [];
              })}
              unseen={unseen}
              attention={state.attention}
              empty={
                appEmpty ? (
                  <EmptyState
                    variant="app"
                    onNewSession={() => setDialogPane(pane.id)}
                    onOpenRecent={openRow}
                  />
                ) : (
                  <EmptyState
                    variant="pane"
                    onNewSession={() => setDialogPane(pane.id)}
                    onOpenRecent={openRow}
                    onMoveHere={() => dispatch({ type: "moveHere", paneId: pane.id })}
                    canMoveHere={canMoveHere(state, pane.id)}
                  />
                )
              }
              renderPanel={(t) => renderPanel(t, pane.id)}
              onFocus={() => dispatch({ type: "focusPane", paneId: pane.id })}
              onClosePane={() => closePane(pane)}
              onDismissError={() => dispatch({ type: "error", paneId: pane.id, message: null })}
              onActivate={(tabId) => dispatch({ type: "activate", tabId })}
              onCloseTab={(t) => requestClose(t, pane.id)}
              dragging={drag?.tabId ?? null}
              drop={drag?.target?.paneId === pane.id ? drag.target : null}
              dropTop={drag?.barHeight}
              onTabMouseDown={onTabMouseDown}
              onMoveTab={moveTabBy}
              onOpenDropped={(files, id) => {
                for (const f of files) showFile(f, { paneId: +id }, +id);
              }}
            />
          ))}
        </div>
        {state.panes.length > 1 && (
          <Suspense>
            <PaneDividers
              sizes={state.panes.map((p) => p.size)}
              onResize={(sizes) => dispatch({ type: "resizePanes", sizes })}
              root={panesRef}
            />
          </Suspense>
        )}
        <div role="status" aria-live="polite" aria-label="Tab moves" className="visually-hidden">
          {announcement.text && <span key={announcement.n}>{announcement.text}</span>}
        </div>
        {asks.length > 0 && (
          <Suspense>
            <NoticeSlot
              asks={asks}
              onShow={(key) => dispatch({ type: "activate", tabId: tabOfKey(key) })}
            />
          </Suspense>
        )}
      </main>
      {dialogPane !== null && (
        <Suspense>
          <NewSessionDialog
            onCancel={() => setDialogPane(null)}
            onError={(m) => fail(dialogPane, m)}
            onStart={(v) => {
              const paneId = dialogPane;
              setDialogPane(null);
              void startSession(paneId, v);
            }}
          />
        </Suspense>
      )}
      <QuickOpenSlot
        open={quickOpen}
        folder={shownFolder}
        recent={recent}
        openFile={(path, o) => {
          setRecent((r) => [path, ...r.filter((p) => p !== path)].slice(0, 20));
          openerFor("quickOpen")(path, o);
        }}
        onClose={() => setQuickOpen(false)}
      />
      {quitAsk && (
        <Suspense>
          <QuitDialog
            sessions={quitAsk.sessions}
            onKeep={() => setQuitAsk(null)}
            onQuit={() => {
              setQuitAsk(null);
              quitAsk.done();
            }}
          />
        </Suspense>
      )}
      {unsaved && edits && (
        <Suspense>
          <edits.UnsavedGuard
            {...unsaved}
            onClose={() => setUnsaved(null)}
            onError={(m) => fail(state.focus, m)}
          />
        </Suspense>
      )}
      {confirm && (
        <Suspense>
          <CloseConfirm
            title={confirm.title}
            onCancel={() => setConfirm(null)}
            onConfirm={confirmClose}
          />
        </Suspense>
      )}
    </Shell>
  );
  return (
    <AgentsContext.Provider value={agents}>
      <TerminalOpener.Provider value={opener}>{view}</TerminalOpener.Provider>
    </AgentsContext.Provider>
  );
}
