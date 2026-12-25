import {
  type ReactNode,
  useCallback,
  useEffect,
  useMemo,
  useState,
  useSyncExternalStore,
} from "react";
import type { AgentResponse } from "../agent-types";
import {
  agentInterrupt,
  agentPrompt,
  agentRespond,
  agentSetEffort,
  agentSetMode,
  agentSetModel,
  type LiveSession,
  onAgentEvent,
} from "../api";
import { Icon } from "../ui/icons";
import { Composer } from "./Composer";
import { LinkRoot } from "./FileLink";
import { MessageList } from "./MessageList";
import type { OutgoingMessage } from "./outgoing";
import { summarizeResponse } from "./reducer";
import { type ChatStore, createChatStore } from "./sessionStore";

type Props = {
  sessionKey: string;
  title: string;
  profileName?: string;
  cwd?: string;
  branch?: string;
  /** Shared state; without it the view keeps its own and listens for its session's events. */
  store?: ChatStore;
  /** Offered once the session has closed. */
  onRestart?: () => void;
  /** Rendered at the end of the chat header. */
  actions?: ReactNode;
  onForked?: (session: LiveSession, draft: string) => void;
};

const DEFAULT_PROFILE = "Use my settings";

function errorText(e: unknown): string {
  const msg = e instanceof Error ? e.message : String(e);
  return `Request failed: ${msg}`;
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
  actions,
}: Props) {
  const store = useOwnStore(sessionKey, shared);
  const subscribe = useCallback(
    (listener: () => void) => store.subscribe(sessionKey, listener),
    [store, sessionKey],
  );
  const state = useSyncExternalStore(subscribe, () => store.get(sessionKey));
  const dispatch = useCallback(
    (action: Parameters<ChatStore["dispatch"]>[1]) => store.dispatch(sessionKey, action),
    [store, sessionKey],
  );
  const [draft, setShownDraft] = useState(() => store.draft(sessionKey));
  const setDraft = useCallback(
    (text: string) => {
      store.setDraft(sessionKey, text);
      setShownDraft(text);
    },
    [store, sessionKey],
  );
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
      dispatch({ kind: "userPrompt", text: m.text, uuid });
      agentPrompt(sessionKey, m.text, {
        uuid,
        attachments: m.attachments.map((a) => a.id),
      }).catch((e) => fail(e, true));
    },
    [sessionKey, fail, dispatch],
  );

  const respond = useCallback(
    (requestId: string, response: AgentResponse) => {
      agentRespond(sessionKey, requestId, response).catch((e) => fail(e, false));
      dispatch({ kind: "answered", requestId, summary: summarizeResponse(response) });
    },
    [sessionKey, fail, dispatch],
  );

  const setMode = useCallback(
    (mode: string) => {
      agentSetMode(sessionKey, mode).catch((e) => fail(e, false));
    },
    [sessionKey, fail],
  );

  const setModel = useCallback(
    (model: string) => {
      agentSetModel(sessionKey, model).catch((e) => fail(e, false));
    },
    [sessionKey, fail],
  );

  const setEffort = useCallback(
    (level: string) => {
      agentSetEffort(sessionKey, level).catch((e) => fail(e, false));
    },
    [sessionKey, fail],
  );

  return (
    <section className="chat-view">
      <header className="chat-header">
        <span className="chat-title">{title}</span>
        {cwd && (
          // The path is truncated from the start so its last segment, the repository, stays visible.
          <span className="chat-repo" title={cwd}>
            <bdi>{cwd}</bdi>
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
        <MessageList items={state.items} onRespond={respond} onEdit={setDraft} />
      </LinkRoot.Provider>
      {state.closed && onRestart && (
        <div className="chat-closed">
          <button type="button" onClick={onRestart}>
            Restart session
          </button>
        </div>
      )}
      <Composer
        sessionKey={sessionKey}
        cwd={cwd}
        disabled={state.closed}
        slashCommands={commands}
        onSend={send}
        value={draft}
        onChange={setDraft}
        running={state.running}
        onInterrupt={() => agentInterrupt(sessionKey).catch((e) => fail(e, false))}
        mode={state.mode}
        modeFromSettings={state.modeFromSettings === true}
        modeNote={state.modeNote}
        onSetMode={setMode}
        models={state.models}
        model={state.model}
        effort={state.effort}
        onSetModel={setModel}
        onSetEffort={setEffort}
        context={state.context}
      />
    </section>
  );
}
