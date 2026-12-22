import { useCallback, useEffect, useReducer, useRef, useState } from "react";
import {
  agentClose,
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
import { ProfilesPanel } from "../profiles/ProfilesPanel";
import { SessionSidebar } from "../SessionSidebar";
import { TerminalTab } from "../TerminalTab";
import { TranscriptView } from "../TranscriptView";
import { LiveSessions } from "./LiveSessions";
import { NewSessionDialog, type NewSessionValues } from "./NewSessionDialog";
import {
  initialWorkspace,
  MAX_PANES,
  reduce,
  stateFromEvent,
  type Tab,
  TRANSCRIPT_TAB,
} from "./store";

const message = (e: unknown) => (e instanceof Error ? e.message : String(e));

// A missing or throwing backend call must surface as a rejection, never as a crash.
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
  const [showProfiles, setShowProfiles] = useState(false);
  const focus = useRef(state.focus);
  focus.current = state.focus;

  const fail = useCallback((paneId: number, e: unknown) => {
    dispatch({ type: "error", paneId, message: message(e) });
  }, []);

  useEffect(() => {
    setParentId(null);
    if (!selected) return;
    let alive = true;
    attempt(() => sessionParent(selected.id)).then(
      (p) => alive && setParentId(p ?? null),
      () => {},
    );
    return () => {
      alive = false;
    };
  }, [selected]);

  useEffect(() => {
    let alive = true;
    const paneId = focus.current;
    Promise.all([attempt(() => agentList()).catch(() => []), attempt(() => ptyList())]).then(
      ([sessions, ptys]) => alive && dispatch({ type: "restore", sessions, ptys }),
      (e) => alive && fail(paneId, e),
    );
    return () => {
      alive = false;
    };
  }, [fail]);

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
        if (next) dispatch({ type: "liveState", key: p.sessionKey, state: next });
      });
    } catch {
      return undefined;
    }
  }, []);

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
      dispatch({
        type: "addChat",
        session: {
          key,
          cwd,
          resumeId: null,
          agentSessionId: null,
          profileId: inherit ? null : v.profileId,
          state: "starting",
        },
      });
    } catch (e) {
      fail(paneId, e);
    }
  };

  const continueInChat = async (sessionId: string) => {
    const paneId = state.panes.find((p) => p.tabs.includes(TRANSCRIPT_TAB))?.id ?? state.focus;
    const cwd = selected?.id === sessionId ? selected.cwd : null;
    if (!cwd) {
      fail(paneId, "This session has no working directory to continue in");
      return;
    }
    try {
      const key = await agentStart({ cwd, resumeId: sessionId });
      dispatch({
        type: "addChat",
        session: {
          key,
          cwd,
          resumeId: sessionId,
          agentSessionId: null,
          profileId: null,
          state: "starting",
        },
      });
    } catch (e) {
      fail(paneId, e);
    }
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

  const openLive = (key: string) => dispatch({ type: "activate", tabId: `chat:${key}` });
  const paneOf = (tabId: string) =>
    state.panes.find((p) => p.tabs.includes(tabId))?.id ?? state.focus;

  const tabFor = (id: string) => state.tabs.find((t) => t.id === id);

  return (
    <>
      <div className="side-column">
        <div className="side-actions">
          <button type="button" onClick={() => setDialogPane(state.focus)}>
            New session
          </button>
        </div>
        <LiveSessions sessions={state.live} onOpen={openLive} />
        <SessionSidebar
          onSelect={() => dispatch({ type: "activate", tabId: TRANSCRIPT_TAB })}
          onSelectRow={setSelected}
        />
      </div>
      <main>
        <div className="tabs">
          <div role="tablist" className="tablist">
            {state.tabs.map((t) => {
              const pane = state.panes.find((p) => p.tabs.includes(t.id));
              const active = pane?.active === t.id;
              return (
                <span key={t.id} className="tab">
                  <button
                    type="button"
                    role="tab"
                    aria-selected={active}
                    onClick={() => dispatch({ type: "activate", tabId: t.id })}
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
                      onClick={() => requestClose(t, paneOf(t.id))}
                    >
                      ×
                    </button>
                  )}
                </span>
              );
            })}
          </div>
          <button
            type="button"
            disabled={state.panes.length >= MAX_PANES}
            onClick={() => dispatch({ type: "split" })}
          >
            Split
          </button>
          <button
            type="button"
            aria-pressed={showProfiles}
            onClick={() => setShowProfiles((v) => !v)}
          >
            Profiles
          </button>
        </div>
        {showProfiles && <ProfilesPanel onChanged={loadProfileNames} />}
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
              {pane.active === null && <p className="pane-empty">Empty pane</p>}
              {pane.tabs.map((id) => {
                const t = tabFor(id);
                if (!t) return null;
                return (
                  <div key={id} className="panel" hidden={pane.active !== id}>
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
        <div className="modal-backdrop">
          <div role="alertdialog" aria-modal="true" aria-label="Close session?" className="modal">
            <h2>Close session?</h2>
            <p>{`This ends the running session in ${confirm.title}.`}</p>
            <div className="modal-actions">
              <button type="button" onClick={() => setConfirm(null)}>
                Cancel
              </button>
              <button type="button" onClick={confirmClose}>
                Close session
              </button>
            </div>
          </div>
        </div>
      )}
    </>
  );
}
