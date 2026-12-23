import { useCallback, useEffect, useState, useSyncExternalStore } from "react";
import type { AgentResponse } from "../agent-types";
import { agentInterrupt, agentPrompt, agentRespond, agentSetMode, onAgentEvent } from "../api";
import { Icon } from "../ui/icons";
import { Composer } from "./Composer";
import { MessageList } from "./MessageList";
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
};

const MODES = ["default", "acceptEdits", "plan"];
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
  const [draft, setDraft] = useState("");

  const fail = useCallback(
    (e: unknown, stopRunning: boolean) => {
      if (stopRunning) dispatch({ kind: "promptFailed" });
      dispatch({ kind: "notice", text: errorText(e) });
    },
    [dispatch],
  );

  const send = useCallback(
    (text: string) => {
      dispatch({ kind: "userPrompt", text });
      agentPrompt(sessionKey, text).catch((e) => fail(e, true));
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

  const customMode = state.mode !== null && !MODES.includes(state.mode);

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
        {customMode ? (
          <span>{`Mode: ${state.mode}`}</span>
        ) : (
          <select
            aria-label="Permission mode"
            value={state.mode ?? "default"}
            disabled={state.closed}
            onChange={(e) => setMode(e.target.value)}
          >
            {MODES.map((m) => (
              <option key={m} value={m}>
                {m}
              </option>
            ))}
          </select>
        )}
      </header>
      <MessageList items={state.items} onRespond={respond} onEdit={setDraft} />
      {state.closed && onRestart && (
        <div className="chat-closed">
          <button type="button" onClick={onRestart}>
            Restart session
          </button>
        </div>
      )}
      <Composer
        disabled={state.closed}
        slashCommands={state.slashCommands}
        onSend={send}
        value={draft}
        onChange={setDraft}
        running={state.running}
        onInterrupt={() => agentInterrupt(sessionKey).catch((e) => fail(e, false))}
        mode={state.mode ?? "default"}
        modes={MODES}
        onSetMode={setMode}
      />
    </section>
  );
}
