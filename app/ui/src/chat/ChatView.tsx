import { useCallback, useEffect, useReducer, useState } from "react";
import type { AgentEvent, AgentResponse } from "../agent-types";
import { agentInterrupt, agentPrompt, agentRespond, agentSetMode, onAgentEvent } from "../api";
import { Composer } from "./Composer";
import { MessageList } from "./MessageList";
import { initialChatState, reduce } from "./reducer";

type Props = {
  sessionKey: string;
  title: string;
  profileName?: string;
  cwd?: string;
  backlog?: (key: string) => AgentEvent[];
};

const MODES = ["default", "acceptEdits", "plan"];

function summarizeResponse(r: AgentResponse): string {
  if (r.kind === "permission") {
    return r.decision === "allowOnce"
      ? "Allowed once"
      : r.decision === "allowAlways"
        ? "Always allowed"
        : "Denied";
  }
  if (r.kind === "plan") return r.approve ? "Approved" : "Rejected";
  return "Answered";
}

function errorText(e: unknown): string {
  const msg = e instanceof Error ? e.message : String(e);
  return `Request failed: ${msg}`;
}

export function ChatView(props: Props) {
  return <ChatSession key={props.sessionKey} {...props} />;
}

function ChatSession({ sessionKey, title, profileName, cwd, backlog }: Props) {
  const [state, dispatch] = useReducer(reduce, undefined, initialChatState);
  const [draft, setDraft] = useState("");

  useEffect(() => {
    for (const event of backlog?.(sessionKey) ?? []) dispatch(event);
    return onAgentEvent((p) => {
      if (p.sessionKey === sessionKey) dispatch(p.event);
    });
  }, [sessionKey, backlog]);

  const fail = useCallback((e: unknown, stopRunning: boolean) => {
    if (stopRunning) dispatch({ kind: "promptFailed" });
    dispatch({ kind: "notice", text: errorText(e) });
  }, []);

  const send = useCallback(
    (text: string) => {
      dispatch({ kind: "userPrompt", text });
      agentPrompt(sessionKey, text).catch((e) => fail(e, true));
    },
    [sessionKey, fail],
  );

  const respond = useCallback(
    (requestId: string, response: AgentResponse) => {
      agentRespond(sessionKey, requestId, response).catch((e) => fail(e, false));
      dispatch({ kind: "answered", requestId, summary: summarizeResponse(response) });
    },
    [sessionKey, fail],
  );

  const customMode = state.mode !== null && !MODES.includes(state.mode);

  return (
    <section className="chat-view">
      <header className="chat-header">
        <strong>{title}</strong>
        {profileName && <span>{profileName}</span>}
        {cwd && <span>{cwd}</span>}
        {customMode ? (
          <span>{`Mode: ${state.mode}`}</span>
        ) : (
          <select
            aria-label="Permission mode"
            value={state.mode ?? "default"}
            disabled={state.closed}
            onChange={(e) => {
              agentSetMode(sessionKey, e.target.value).catch((err) => fail(err, false));
            }}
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
      {state.running && (
        <button
          type="button"
          onClick={() => agentInterrupt(sessionKey).catch((e) => fail(e, false))}
        >
          Interrupt
        </button>
      )}
      <Composer
        disabled={state.closed}
        slashCommands={state.slashCommands}
        onSend={send}
        value={draft}
        onChange={setDraft}
      />
    </section>
  );
}
