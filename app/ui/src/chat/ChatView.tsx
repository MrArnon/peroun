import {
  lazy,
  type ReactNode,
  Suspense,
  useCallback,
  useEffect,
  useMemo,
  useRef,
  useState,
  useSyncExternalStore,
} from "react";
import type { AgentResponse, Feature, SentImage } from "../agent-types";
import {
  agentAuthenticate,
  agentFork,
  agentInterrupt,
  agentPrompt,
  agentRespond,
  agentRewindFiles,
  agentSetAgentMode,
  agentSetConfig,
  agentSetEffort,
  agentSetMode,
  agentSetModel,
  type LiveSession,
  onAgentEvent,
} from "../api";
import { AGENT_START_NOTE_MS } from "../releaseLimits";
import { Icon } from "../ui/icons";
import { Composer } from "./Composer";
import { LinkRoot } from "./FileLink";
import { MessageList } from "./MessageList";
import { lastModels, rememberModels } from "./modelCache";
import type { OutgoingMessage } from "./outgoing";
import { PlanLimitsSlot } from "./planLimits/PlanLimitsSlot";
import { enqueue, queueOf, setPaused, takeNext, useQueue } from "./queue";
import { summarizeResponse } from "./reducer";
import { type ChatStore, createChatStore } from "./sessionStore";
import { TasksSlot } from "./TasksSlot";
import "./chat-extras.css";

const QueueList = lazy(() => import("./QueueList").then((m) => ({ default: m.QueueList })));

type Props = {
  sessionKey: string;
  title: string;
  profileName?: string;
  cwd?: string;
  branch?: string;
  /** Shared state; without it the view keeps its own and listens for its session's events. */
  store?: ChatStore;
  /** Offered once the session has closed. */
  // texts: messages the agent returned unsent, sent again once the session restarts
  onRestart?: (texts?: string[]) => void;
  // A new session in the same place, sent the returned texts; a finished sign-in calls it.
  onStartAgain?: (texts?: string[]) => void;
  /** Rendered at the end of the chat header. */
  actions?: ReactNode;
  onForked?: (session: LiveSession, draft: string) => void;
  /** Another agent's id; such a session can do nothing more until its `ready` says so. */
  agentId?: string | null;
  profileId?: string | null;
  /** Where the message box keeps its draft. */
  draftKey?: string;
};

const DEFAULT_PROFILE = "Use my settings";

function errorText(e: unknown): string {
  const msg = e instanceof Error ? e.message : String(e);
  return `Request failed: ${msg}`;
}

/** The folder without its last segment when that segment is the session's name; a root stays. */
function shownPath(path: string, name?: string): string {
  const i = Math.max(path.lastIndexOf("/"), path.lastIndexOf("\\"));
  if (i < 0 || path.slice(i + 1) !== name) return path;
  const head = path.slice(0, i);
  return head === "" || head.endsWith(":") ? path.slice(0, i + 1) : head;
}

export function ChatView(props: Props) {
  return <ChatSession key={props.sessionKey} {...props} />;
}

function useOwnStore(sessionKey: string, shared: ChatStore | undefined): ChatStore {
  const [own] = useState(() => (shared ? null : createChatStore()));
  useEffect(() => {
    if (!own) return;
    own.settle(sessionKey);
    return onAgentEvent((p) => {
      if (p.sessionKey === sessionKey) own.dispatch(sessionKey, p.event, p.seq);
    });
  }, [own, sessionKey]);
  return shared ?? (own as ChatStore);
}

function ChatSession({
  sessionKey,
  title,
  profileName,
  cwd,
  branch,
  store: shared,
  onRestart,
  onStartAgain,
  actions,
  onForked,
  agentId,
  profileId,
  draftKey,
}: Props) {
  const store = useOwnStore(sessionKey, shared);
  const subscribe = useCallback(
    (listener: () => void) => store.subscribe(sessionKey, listener),
    [store, sessionKey],
  );
  const state = useSyncExternalStore(subscribe, () => store.get(sessionKey));
  const queued = useQueue(sessionKey).items.length;
  const dispatch = useCallback(
    (action: Parameters<ChatStore["dispatch"]>[1]) => store.dispatch(sessionKey, action),
    [store, sessionKey],
  );
  const [draft, setShownDraft] = useState(() => store.draft(sessionKey));
  useEffect(
    () => store.subscribe(sessionKey, () => setShownDraft(store.draft(sessionKey))),
    [store, sessionKey],
  );
  const setDraft = useCallback(
    (text: string) => {
      store.setDraft(sessionKey, text);
      setShownDraft(text);
    },
    [store, sessionKey],
  );
  const modelsKey = `${agentId ?? "default"}:${profileId ?? "inherit"}`;
  useEffect(() => {
    if (state.models) rememberModels(modelsKey, state.models);
  }, [state.models, modelsKey]);
  const lastList = useMemo(
    () => (state.models ? null : lastModels(modelsKey)),
    [state.models, modelsKey],
  );
  // Messages the agent never got go back in the box, before what was typed since.
  const returned = state.returnedTexts;
  // An account sign-in waiting keeps them, to send once it is done.
  const accountWaits = state.items.some((i) => i.kind === "signIn" && i.account);
  useEffect(() => {
    if (!returned || accountWaits) return;
    const texts = store.get(sessionKey).returnedTexts;
    if (!texts) return;
    dispatch({ kind: "returnedTaken" });
    setDraft([...texts, store.draft(sessionKey)].filter((t) => t !== "").join("\n\n"));
  }, [returned, accountWaits, store, sessionKey, dispatch, setDraft]);
  const [starting, setStarting] = useState(false);
  const waitingForAgent = !state.agentAnswered && !state.closed;
  useEffect(() => {
    setStarting(false);
    if (!waitingForAgent) return;
    const timer = setTimeout(() => setStarting(true), AGENT_START_NOTE_MS);
    return () => clearTimeout(timer);
  }, [waitingForAgent]);
  const commands = useMemo(
    () =>
      state.commands ??
      state.slashCommands.map((name) => ({ name, description: "", argumentHint: "" })),
    [state.commands, state.slashCommands],
  );

  const fail = useCallback(
    (e: unknown, stopRunning: boolean) => {
      if (stopRunning) dispatch({ kind: "promptFailed" });
      dispatch({ kind: "notice", text: errorText(e) });
    },
    [dispatch],
  );

  const send = useCallback(
    (m: OutgoingMessage) => {
      const uuid = crypto.randomUUID();
      const images: (SentImage & { previewDataUrl?: string })[] = [];
      const files: { kind: "file" | "folder"; name: string }[] = [];
      for (const { kind, name, mediaType, bytes, previewDataUrl } of m.attachments) {
        if (kind === "image" && mediaType)
          images.push({ name, mediaType, bytes, previewDataUrl: previewDataUrl ?? undefined });
        else files.push({ kind: kind === "folder" ? kind : "file", name });
      }
      dispatch({ kind: "userPrompt", text: m.text, uuid, images, files });
      agentPrompt(sessionKey, m.text, {
        uuid,
        attachments: m.attachments.map((a) => a.id),
      }).catch((e) => fail(e, true));
    },
    [sessionKey, fail, dispatch],
  );

  const [note, setNote] = useState({ n: 0, text: "", shown: false });
  const say = useCallback(
    (text: string, shown = false) => setNote((p) => ({ n: p.n + 1, text, shown })),
    [],
  );

  const sendNext = useCallback(() => {
    const q = takeNext(sessionKey);
    if (!q) return;
    setPaused(sessionKey, false);
    say("Sending queued message");
    send(q.message);
  }, [sessionKey, say, send]);

  // `idle`: a continue at a limit's reset goes at once when no turn runs, even past a paused queue.
  const onSend = useCallback(
    (m: OutgoingMessage, idle = !queueOf(sessionKey).items.length) => {
      if (!store.get(sessionKey).running && idle) return send(m);
      if (!enqueue(sessionKey, m)) {
        say("Up to 10 queued messages.", true);
        return false;
      }
      say("Message queued");
    },
    [store, sessionKey, send, say],
  );

  useEffect(() => {
    const stop = import("./limitContinue").then(
      (l) => l.registerSender(sessionKey, (text) => void onSend({ text, attachments: [] }, true)),
      () => () => {},
    );
    return () => void stop.then((f) => f());
  }, [sessionKey, onSend]);

  // The queue moves only when a turn ends, so answering a request alone sends nothing.
  const wasRunning = useRef(state.running);
  const stopping = useRef(false);
  const editingRow = useRef<string | null>(null);
  useEffect(() => {
    const ended = wasRunning.current && !state.running;
    wasRunning.current = state.running;
    if (!ended) return;
    const stopped = stopping.current;
    stopping.current = false;
    const { items, paused } = queueOf(sessionKey);
    if (state.closed || !items.length) return;
    if (stopped || state.lastTurn !== "ok" || items[0].id === editingRow.current)
      setPaused(sessionKey, true);
    else if (!paused && !state.items.some((i) => i.kind === "request" && i.status === "pending"))
      sendNext();
  }, [state, sessionKey, sendNext]);

  const respond = useCallback(
    (requestId: string, response: AgentResponse) => {
      agentRespond(sessionKey, requestId, response).catch((e) => fail(e, false));
      dispatch({ kind: "answered", requestId, summary: summarizeResponse(response) });
    },
    [sessionKey, fail, dispatch],
  );

  const [busy, setBusy] = useState<ReadonlySet<string>>(() => new Set());
  const act = useCallback(
    (uuid: string, text: string, rewind?: boolean) => {
      setBusy((b) => new Set(b).add(uuid));
      (rewind === undefined
        ? agentRewindFiles(sessionKey, uuid)
        : agentFork(sessionKey, uuid, rewind)
      )
        .then((a) => {
          if (a.outcome === "forked") onForked?.(a.session, text);
          if (a.outcome === "unavailable") dispatch({ kind: "notice", text: a.reason });
        })
        .catch((e) => fail(e, false))
        .finally(() => setBusy((b) => new Set([...b].filter((u) => u !== uuid))));
    },
    [sessionKey, onForked, dispatch, fail],
  );
  const onRewind = useCallback((uuid: string) => act(uuid, ""), [act]);
  const { features, agentModes, options } = state;
  const has = (f: Feature) => (features ? features.includes(f) : !agentId);
  const other = !!agentId || state.agent !== null || (features !== null && !has("rewind"));
  const messageActions = useMemo(
    () =>
      ({
        availability: state.closed ? "closed" : state.running ? "running" : "ready",
        busy,
        onRewind,
        onFork: act,
      }) as const,
    [state.closed, state.running, busy, onRewind, act],
  );
  // The mode menu and the model picker carry these two.
  const model = options.find((o) => o.type === "select" && o.category === "model");
  const shownOptions = options.filter((o) => o !== model && o.id !== agentModes?.configId);
  // The call answers at once; the card waits for the next sign-in request or `ready`.
  const onSignIn = useCallback(
    (methodId: string) => agentAuthenticate(sessionKey, methodId),
    [sessionKey],
  );
  const onRetry = useCallback(() => agentAuthenticate(sessionKey, ""), [sessionKey]);
  const startAgain = useRef(onStartAgain);
  startAgain.current = onStartAgain;
  const onSignedIn = useCallback(
    () => startAgain.current?.(store.get(sessionKey).returnedTexts),
    [store, sessionKey],
  );

  // A failed call shows as a notice; the agent's own report changes the chat.
  const quietly = (call: Promise<unknown>) => void call.catch((e) => fail(e, false));

  return (
    <section className="chat-view">
      <header className="chat-header">
        <span className="chat-title" title={title}>
          {title}
        </span>
        {cwd && (
          // The path is truncated from the start so its last segment, the repository, stays visible.
          <span className="chat-repo" title={cwd}>
            <bdi>{shownPath(cwd, title)}</bdi>
          </span>
        )}
        {branch && (
          <span className="chat-branch">
            <Icon name="branch" />
            {branch}
          </span>
        )}
        {profileName && profileName !== DEFAULT_PROFILE && (
          <span className="chat-profile">{profileName}</span>
        )}
        {actions}
      </header>
      <LinkRoot.Provider value={cwd}>
        <MessageList
          items={state.items}
          onRespond={respond}
          onEdit={setDraft}
          onSignIn={onSignIn}
          onRetry={onRetry}
          onSignedIn={onSignedIn}
          session={sessionKey}
          // Each action rewinds files, forks, or both, so the menu needs both.
          messageActions={has("rewind") && has("fork") ? messageActions : undefined}
        />
      </LinkRoot.Provider>
      {state.closed && onRestart && (
        <div className="chat-closed">
          <button type="button" onClick={() => onRestart()}>
            Restart session
          </button>
        </div>
      )}
      {has("tasks") && (
        <TasksSlot
          sessionKey={sessionKey}
          tasks={Object.values(state.tasks ?? {})}
          onClearFinished={() => dispatch({ kind: "clearFinishedTasks" })}
        />
      )}
      <Suspense
        fallback={
          queued > 0 && (
            <p className="queue-note" role="status">
              Loading queue…
            </p>
          )
        }
      >
        <QueueList
          sessionKey={sessionKey}
          canSend={!state.running && !state.closed}
          onSendNext={sendNext}
          editingRow={editingRow}
        />
      </Suspense>
      <div
        className={note.shown ? "queue-note" : "visually-hidden"}
        role="status"
        aria-live="polite"
      >
        {note.text && <p key={note.n}>{note.text}</p>}
      </div>
      <PlanLimitsSlot sessionKey={sessionKey} connection={profileId ?? "inherit"} place="line" />
      <Composer
        sessionKey={sessionKey}
        draftKey={draftKey}
        cwd={cwd}
        disabled={state.closed}
        slashCommands={commands}
        onSend={onSend}
        value={draft}
        onChange={setDraft}
        running={state.running}
        onInterrupt={() => {
          stopping.current = true;
          agentInterrupt(sessionKey).catch((e) => {
            stopping.current = false;
            fail(e, false);
          });
        }}
        // Another agent offers only its own modes.
        mode={other ? undefined : state.mode}
        modeFromSettings={state.modeFromSettings === true}
        modeNote={state.modeNote}
        modeRefusals={state.modeRefusals}
        onSetMode={(mode) => quietly(agentSetMode(sessionKey, mode))}
        models={state.models ?? lastList ?? (other ? undefined : [])}
        modelsKnown={state.models ? "agent" : lastList ? "last" : other ? undefined : "none"}
        pendingOptions={state.pendingOptions}
        starting={starting}
        model={state.model}
        effort={state.effort}
        onSetModel={(model) => quietly(agentSetModel(sessionKey, model))}
        onSetEffort={(level) => quietly(agentSetEffort(sessionKey, level))}
        agentModes={agentModes}
        onSetAgentMode={(id) => quietly(agentSetAgentMode(sessionKey, id))}
        agentOptions={shownOptions}
        onSetOption={(id, value) => quietly(agentSetConfig(sessionKey, id, value))}
        features={features}
        context={state.context}
      />
    </section>
  );
}
