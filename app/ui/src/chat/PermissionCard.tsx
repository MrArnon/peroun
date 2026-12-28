import { useRef, useState } from "react";
import type { AgentEvent, AgentResponse } from "../agent-types";
import { FileDiffs } from "./ToolCard";

export type CardProps = {
  event: AgentEvent;
  status: "pending" | "answered" | "cancelled";
  summary: string | null;
  onRespond: (r: AgentResponse) => void;
};

export type RequestCardProps<K extends AgentEvent["kind"]> = Omit<CardProps, "event"> & {
  event: Extract<AgentEvent, { kind: K }>;
};

function describeInput(input: unknown): string {
  if (input && typeof input === "object") {
    const o = input as Record<string, unknown>;
    if (typeof o.command === "string") return o.command;
    if (typeof o.file_path === "string") return o.file_path;
  }
  try {
    return JSON.stringify(input, null, 2) ?? String(input);
  } catch {
    return String(input);
  }
}

export function PermissionCard(props: CardProps) {
  const { event } = props;
  if (event.kind !== "permissionRequest") return null;
  return <PermissionCardBody {...props} event={event} />;
}

function PermissionCardBody({
  event,
  status,
  summary,
  onRespond,
}: RequestCardProps<"permissionRequest">) {
  const [message, setMessage] = useState("");
  const denyRef = useRef<HTMLButtonElement>(null);
  const allowRef = useRef<HTMLButtonElement>(null);
  const sent = useRef(false);
  const [done, setDone] = useState(false);

  const respond = (r: AgentResponse) => {
    if (sent.current) return;
    sent.current = true;
    setDone(true);
    onRespond(r);
  };

  if (status === "answered") {
    return (
      <div className="card card-collapsed">
        <span>{event.toolName}</span>: <span>{summary ?? "Answered"}</span>
      </div>
    );
  }
  if (status === "cancelled") {
    return (
      <div className="card card-collapsed">
        <span>{event.toolName}</span>: <span>Cancelled</span>
      </div>
    );
  }

  const canAllowOnce = event.canAllowOnce !== false;
  const deny = (): AgentResponse =>
    message
      ? { kind: "permission", decision: "deny", message }
      : { kind: "permission", decision: "deny" };

  return (
    // biome-ignore lint/a11y/noStaticElementInteractions: card-level shortcuts
    <div
      className="card permission-card"
      onKeyDown={(e) => {
        if (e.key === "Escape") {
          e.preventDefault();
          denyRef.current?.focus();
        } else if (canAllowOnce && e.key === "Enter" && !e.nativeEvent.isComposing) {
          const t = e.target as HTMLElement;
          if (t !== allowRef.current && t.closest("button,input,textarea,select,a")) return;
          e.preventDefault();
          respond({ kind: "permission", decision: "allowOnce" });
        }
      }}
    >
      <div className="card-title">{`Permission requested: ${event.toolName}`}</div>
      <pre className="card-input">{describeInput(event.input)}</pre>
      <FileDiffs name={event.toolName} input={event.input} epoch="pending" />
      {event.autoModeUnchecked && (
        <p className="card-note">
          Auto mode could not check this call. Allowing it covers this call only.
        </p>
      )}
      <textarea
        aria-label="Deny message"
        placeholder="Optional message if denying"
        value={message}
        onChange={(e) => setMessage(e.target.value)}
      />
      <div className="card-actions">
        {canAllowOnce && (
          <button
            type="button"
            data-variant="primary"
            ref={allowRef}
            disabled={done}
            onClick={() => respond({ kind: "permission", decision: "allowOnce" })}
          >
            Allow once
          </button>
        )}
        {event.canAllowAlways && !event.autoModeUnchecked && (
          <button
            type="button"
            disabled={done}
            onClick={() => respond({ kind: "permission", decision: "allowAlways" })}
          >
            Always allow
          </button>
        )}
        <button type="button" ref={denyRef} disabled={done} onClick={() => respond(deny())}>
          Deny
        </button>
      </div>
    </div>
  );
}
