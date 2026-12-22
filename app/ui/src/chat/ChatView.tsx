import { useCallback, useEffect, useReducer, useState } from "react";
import type { AgentResponse } from "../agent-types";
import { agentInterrupt, agentPrompt, agentRespond, agentSetMode, onAgentEvent } from "../api";
import { Composer } from "./Composer";
import { MessageList } from "./MessageList";
import { initialChatState, reduce } from "./reducer";

type Props = { sessionKey: string; title: string; profileName?: string; cwd?: string };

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

export function ChatView({ sessionKey, title, profileName, cwd }: Props) {
  const [state, dispatch] = useReducer(reduce, undefined, initialChatState);
  const [draft, setDraft] = useState("");

  useEffect(() => {
    return onAgentEvent((p) => {
      if (p.sessionKey === sessionKey) dispatch(p.event);
    });
  }, [sessionKey]);

  const send = useCallback(
    (text: string) => {
      dispatch({ kind: "userPrompt", text });
      agentPrompt(sessionKey, text).catch(() => {});
    },
    [sessionKey],
  );

  const respond = useCallback(
    (requestId: string, response: AgentResponse) => {
      agentRespond(sessionKey, requestId, response).catch(() => {});
      dispatch({ kind: "answered", requestId, summary: summarizeResponse(response) });
    },
    [sessionKey],
  );

  const modes = state.mode && !MODES.includes(state.mode) ? [state.mode] : MODES;

  return (
    <section className="chat-view">
      <header className="chat-header">
        <strong>{title}</strong>
        {profileName && <span>{profileName}</span>}
        {cwd && <span>{cwd}</span>}
        {state.mode && !MODES.includes(state.mode) ? (
          <span>{state.mode}</span>
        ) : (
          <select
            aria-label="Permission mode"
            value={state.mode ?? "default"}
            disabled={state.closed}
            onChange={(e) => {
              agentSetMode(sessionKey, e.target.value).catch(() => {});
            }}
          >
            {modes.map((m) => (
              <option key={m} value={m}>
                {m}
              </option>
            ))}
          </select>
        )}
      </header>
      <MessageList items={state.items} onRespond={respond} onEdit={setDraft} />
      {state.running && (
        <button type="button" onClick={() => agentInterrupt(sessionKey).catch(() => {})}>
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
