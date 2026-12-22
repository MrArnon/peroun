import { type KeyboardEvent, useCallback, useEffect, useReducer, useRef, useState } from "react";
import {
  type AgentState,
  agentClose,
  agentHistory,
  agentList,
  agentStart,
  onAgentEvent,
  profilesList,
  ptyClose,
  ptyList,
  ptyOpenResume,
  type SessionRow,
  sessionParent,
  worktreeCreate,
} from "../api";
import { ChatView } from "../chat/ChatView";
import { createChatStore, type HistoryEntry } from "../chat/sessionStore";
import { SessionSidebar } from "../SessionSidebar";
import { StatusBar } from "../StatusBar";
import { TerminalTab } from "../TerminalTab";
import { TranscriptView } from "../TranscriptView";
import { Icon } from "../ui/icons";
import { LiveSessions } from "./LiveSessions";
import { NewSessionDialog, type NewSessionValues } from "./NewSessionDialog";
import { SettingsView } from "./SettingsView";
import { Shell } from "./Shell";
import {
  initialWorkspace,
  layoutOf,
  loadLayout,
  MAX_PANES,
  reduce,
  saveLayout,
  stateFromEvent,
  type Tab,
  TRANSCRIPT_TAB,
} from "./store";
import { useFocusedStatus } from "./useFocusedStatus";
import { useModal } from "./useModal";

const message = (e: unknown) => (e instanceof Error ? e.message : String(e));

function attempt<T>(f: () => Promise<T>): Promise<T> {
  try {
    return Promise.resolve(f());
  } catch (e) {
    return Promise.reject(e);
  }
}

function tabTitle(t: Tab): string {
  if (t.kind === "chat") return t.title;
  if (t.kind === "terminal") return "Terminal";
  return "Transcript";
}

function CloseConfirm(props: { title: string; onCancel: () => void; onConfirm: () => void }) {
  const ref = useRef<HTMLDivElement>(null);
  useModal(ref, props.onCancel);
  return (
    <div className="modal-backdrop">
      <div
        ref={ref}
        role="alertdialog"
        aria-modal="true"
        aria-label="Close session?"
        className="modal"
      >
        <h2>Close session?</h2>
        <p>{`This ends the running session in ${props.title}.`}</p>
        <div className="modal-actions">
          <button type="button" data-autofocus onClick={props.onCancel}>
            Cancel
          </button>
          <button type="button" onClick={props.onConfirm}>
            Close session
          </button>
        </div>
      </div>
    </div>
  );
}

export function Workspace() {
  const [state, dispatch] = useReducer(reduce, undefined, initialWorkspace);
  const [selected, setSelected] = useState<SessionRow | null>(null);
  const [parentId, setParentId] = useState<string | null>(null);
  const [dialogPane, setDialogPane] = useState<number | null>(null);
  const [confirm, setConfirm] = useState<{
    tabId: string;
    key: string;
    paneId: number;
    title: string;
  } | null>(null);
  const [profileNames, setProfileNames] = useState<Record<string, string>>({});
  const [restored, setRestored] = useState(false);
  const [chats] = useState(createChatStore);
  const lastState = useRef(new Map<string, AgentState>());
  const focused = useFocusedStatus(state, chats, profileNames);
  const focus = useRef(state.focus);
  focus.current = state.focus;

  const fail = useCallback((paneId: number, e: unknown) => {
    dispatch({ type: "error", paneId, message: message(e) });
  }, []);

  useEffect(() => {
    setParentId(null);
    if (!selected) return;
    let alive = true;
    const paneId = focus.current;
    attempt(() => sessionParent(selected.id)).then(
      (p) => alive && setParentId(p ?? null),
      (e) => alive && fail(paneId, e),
    );
    return () => {
      alive = false;
    };
  }, [selected, fail]);

  useEffect(() => {
    let alive = true;
    const paneId = focus.current;
    const layout = loadLayout();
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
        const settle = () => chats.settle(s.key, s.state);
        if (s.state === "closed") settle();
        else
          attempt(() => agentHistory(s.key)).then(
            (h) =>
              Array.isArray(h) ? chats.hydrate(s.key, h as HistoryEntry[], s.state) : settle(),
            settle,
          );
      }
    });
    return () => {
      alive = false;
    };
  }, [fail, chats]);

  useEffect(() => {
    if (restored) saveLayout(layoutOf(state));
  }, [restored, state]);

  const loadProfileNames = useCallback(() => {
    attempt(() => profilesList()).then(
      (list) => setProfileNames(Object.fromEntries(list.map((p) => [p.id, p.name]))),
      () => {},
    );
  }, []);

  useEffect(() => loadProfileNames(), [loadProfileNames]);

  useEffect(() => {
    try {
      return onAgentEvent((p) => {
        const next = stateFromEvent(p.event);
        if (next) {
          lastState.current.set(p.sessionKey, next);
          dispatch({ type: "liveState", key: p.sessionKey, state: next });
        }
        if (p.event.kind === "ready") {
          const agentSessionId = p.event.agentSessionId;
          dispatch({ type: "agentSession", key: p.sessionKey, agentSessionId });
        }
        chats.dispatch(p.sessionKey, p.event, p.seq);
      });
    } catch {
      return undefined;
    }
  }, [chats]);

  const profileNameFor = (key: string): string | undefined =>
    profileNames[state.live.find((l) => l.key === key)?.profileId ?? "inherit"];

  const startSession = async (paneId: number, v: NewSessionValues) => {
    try {
      let cwd = v.repo;
      if (v.worktree) {
        const made = await worktreeCreate(v.repo, {
          description: v.worktree.description,
          ...(v.worktree.ticket ? { ticket: v.worktree.ticket } : {}),
        });
        cwd = made.path;
      }
      const inherit = v.profileId === "inherit";
      const key = await agentStart({
        cwd,
        ...(v.permissionMode ? { permissionMode: v.permissionMode } : {}),
        ...(inherit ? {} : { profileId: v.profileId }),
      });
      chats.settle(key);
      dispatch({
        type: "addChat",
        session: {
          key,
          cwd,
          resumeId: null,
          agentSessionId: null,
          profileId: inherit ? null : v.profileId,
          state: lastState.current.get(key) ?? "starting",
        },
      });
    } catch (e) {
      fail(paneId, e);
    }
  };

  const continueInChat = async (sessionId: string) => {
    const paneId = state.panes.find((p) => p.tabs.includes(TRANSCRIPT_TAB))?.id ?? state.focus;
    const cwd = selected?.id === sessionId ? selected.projectCwd || selected.cwd : null;
    if (!cwd) {
      fail(paneId, "This session has no working directory to continue in");
      return;
    }
    try {
      const key = await agentStart({ cwd, resumeId: sessionId });
      chats.settle(key);
      dispatch({
        type: "addChat",
        session: {
          key,
          cwd,
          resumeId: sessionId,
          agentSessionId: null,
          profileId: null,
          state: lastState.current.get(key) ?? "starting",
        },
      });
    } catch (e) {
      fail(paneId, e);
    }
  };

  const restartFor = (key: string, paneId: number): (() => void) | undefined => {
    const live = state.live.find((l) => l.key === key);
    const resumeId = live?.agentSessionId ?? live?.resumeId;
    if (!live || !resumeId) return undefined;
    return () => {
      attempt(() =>
        agentStart({
          cwd: live.cwd,
          resumeId,
          ...(live.profileId ? { profileId: live.profileId } : {}),
        }),
      ).then(
        (next) => {
          chats.settle(next);
          chats.carry(key, next, "Session restarted");
          dispatch({
            type: "replaceChat",
            oldKey: key,
            session: {
              key: next,
              cwd: live.cwd,
              resumeId,
              agentSessionId: null,
              profileId: live.profileId,
              state: lastState.current.get(next) ?? "starting",
            },
          });
        },
        (e) => fail(paneId, e),
      );
    };
  };

  const openTerminal = (sessionId: string) => {
    const paneId = state.focus;
    ptyOpenResume(sessionId, { cols: 120, rows: 30 }).then(
      (ptyId) => dispatch({ type: "addTerminal", ptyId, sessionId }),
      (e) => fail(paneId, e),
    );
  };

  const requestClose = (tab: Tab, paneId: number) => {
    if (tab.kind === "terminal") {
      ptyClose(tab.ptyId).catch((e) => fail(paneId, e));
      dispatch({ type: "removeTab", tabId: tab.id });
    } else if (tab.kind === "chat") {
      const live = state.live.find((l) => l.key === tab.key);
      if (live && live.state !== "closed")
        setConfirm({ tabId: tab.id, key: tab.key, paneId, title: tab.title });
      else dispatch({ type: "removeTab", tabId: tab.id });
    }
  };

  const confirmClose = () => {
    if (!confirm) return;
    const { tabId, key, paneId } = confirm;
    setConfirm(null);
    agentClose(key).then(
      () => {
        dispatch({ type: "liveState", key, state: "closed" });
        dispatch({ type: "removeTab", tabId });
      },
      (e) => fail(paneId, e),
    );
  };

  const moveTab = (e: KeyboardEvent<HTMLElement>, tabs: string[], active: string | null) => {
    const at = active ? tabs.indexOf(active) : -1;
    let to = -1;
    if (e.key === "ArrowRight") to = (at + 1) % tabs.length;
    else if (e.key === "ArrowLeft") to = (at - 1 + tabs.length) % tabs.length;
    else if (e.key === "Home") to = 0;
    else if (e.key === "End") to = tabs.length - 1;
    if (to < 0) return;
    e.preventDefault();
    dispatch({ type: "activate", tabId: tabs[to] });
    document.getElementById(`tab-${tabs[to]}`)?.focus();
  };

  const openLive = (key: string) => dispatch({ type: "activate", tabId: `chat:${key}` });

  const tabFor = (id: string) => state.tabs.find((t) => t.id === id);

  return (
    <Shell
      sessionActions={
        <button type="button" className="sidebar-action" onClick={() => setDialogPane(state.focus)}>
          <Icon name="plus" />
          New session
        </button>
      }
      sessions={
        <>
          <LiveSessions
            sessions={state.live}
            onOpen={openLive}
            onDismiss={(key) => dispatch({ type: "dismissLive", key })}
          />
          <SessionSidebar
            onSelect={() => dispatch({ type: "activate", tabId: TRANSCRIPT_TAB })}
            onSelectRow={setSelected}
          />
        </>
      }
      settings={<SettingsView onProfilesChanged={loadProfileNames} />}
      status={<StatusBar {...focused} />}
    >
      <main>
        <div className="tabs">
          <button
            type="button"
            disabled={state.panes.length >= MAX_PANES}
            onClick={() => dispatch({ type: "split" })}
          >
            Split
          </button>
        </div>
        <div className="panes" data-count={state.panes.length}>
          {state.panes.map((pane, i) => (
            <section
              key={pane.id}
              aria-label={`Pane ${i + 1}`}
              className={pane.id === state.focus ? "pane pane-focused" : "pane"}
              onMouseDown={() => dispatch({ type: "focusPane", paneId: pane.id })}
              onFocusCapture={() => dispatch({ type: "focusPane", paneId: pane.id })}
            >
              {state.panes.length > 1 && (
                <button
                  type="button"
                  className="pane-close"
                  aria-label={`Close pane ${i + 1}`}
                  onClick={() => dispatch({ type: "closePane", paneId: pane.id })}
                >
                  ×
                </button>
              )}
              {pane.error && (
                <p role="alert" className="pane-error">
                  {pane.error}{" "}
                  <button
                    type="button"
                    onClick={() => dispatch({ type: "error", paneId: pane.id, message: null })}
                  >
                    Dismiss
                  </button>
                </p>
              )}
              {pane.tabs.length > 0 && (
                <div
                  role="tablist"
                  aria-label={`Pane ${i + 1} tabs`}
                  className="tablist"
                  onKeyDown={(e) => moveTab(e, pane.tabs, pane.active)}
                >
                  {pane.tabs.map((id) => {
                    const t = tabFor(id);
                    if (!t) return null;
                    const active = pane.active === id;
                    return (
                      <span key={id} className="tab">
                        <button
                          type="button"
                          role="tab"
                          id={`tab-${id}`}
                          aria-controls={`panel-${id}`}
                          aria-selected={active}
                          tabIndex={active ? 0 : -1}
                          onClick={() => dispatch({ type: "activate", tabId: id })}
                        >
                          {tabTitle(t)}
                          {t.kind === "terminal" && (
                            <>
                              {" "}
                              <span className="tab-session">{t.sessionId.slice(0, 8)}</span>
                            </>
                          )}
                        </button>
                        {t.kind !== "transcript" && (
                          <button
                            type="button"
                            aria-label={`Close ${t.kind === "terminal" ? `Terminal ${t.sessionId.slice(0, 8)}` : tabTitle(t)}`}
                            onClick={() => requestClose(t, pane.id)}
                          >
                            ×
                          </button>
                        )}
                      </span>
                    );
                  })}
                </div>
              )}
              {pane.active === null && <p className="pane-empty">Empty pane</p>}
              {pane.tabs.map((id) => {
                const t = tabFor(id);
                if (!t) return null;
                return (
                  <div
                    key={id}
                    id={`panel-${id}`}
                    role="tabpanel"
                    aria-labelledby={`tab-${id}`}
                    className="panel"
                    hidden={pane.active !== id}
                  >
                    {t.kind === "transcript" &&
                      (selected ? (
                        <TranscriptView
                          sessionId={selected.id}
                          parentId={parentId}
                          onOpenTerminal={openTerminal}
                          onContinue={continueInChat}
                        />
                      ) : (
                        <p>Select a session</p>
                      ))}
                    {t.kind === "chat" && (
                      <ChatView
                        sessionKey={t.key}
                        title={t.title}
                        cwd={t.cwd}
                        profileName={profileNameFor(t.key)}
                        store={chats}
                        onRestart={restartFor(t.key, pane.id)}
                      />
                    )}
                    {t.kind === "terminal" && <TerminalTab ptyId={t.ptyId} exited={t.exited} />}
                  </div>
                );
              })}
            </section>
          ))}
        </div>
      </main>
      {dialogPane !== null && (
        <NewSessionDialog
          onCancel={() => setDialogPane(null)}
          onError={(m) => fail(dialogPane, m)}
          onStart={(v) => {
            const paneId = dialogPane;
            setDialogPane(null);
            void startSession(paneId, v);
          }}
        />
      )}
      {confirm && (
        <CloseConfirm
          title={confirm.title}
          onCancel={() => setConfirm(null)}
          onConfirm={confirmClose}
        />
      )}
    </Shell>
  );
}
