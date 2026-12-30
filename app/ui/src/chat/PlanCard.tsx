import { useId, useRef, useState } from "react";
import type { AgentResponse } from "../agent-types";
import { MarkdownText } from "../MarkdownText";
import type { CardProps, RequestCardProps } from "./PermissionCard";

export function PlanCard(props: CardProps) {
  const { event } = props;
  if (event.kind !== "planRequest") return null;
  return <PlanCardBody {...props} event={event} />;
}

function PlanCardBody({ event, status, summary, onRespond }: RequestCardProps<"planRequest">) {
  const [feedback, setFeedback] = useState("");
  const sent = useRef(false);
  const [done, setDone] = useState(false);
  const hintId = useId();

  const respond = (r: AgentResponse) => {
    if (sent.current) return;
    sent.current = true;
    setDone(true);
    onRespond(r);
  };

  const text = feedback.trim();
  const keepPlanning = () =>
    respond(
      text ? { kind: "plan", approve: false, feedback: text } : { kind: "plan", approve: false },
    );

  if (status === "answered") {
    return (
      <div className="card card-collapsed">
        <span>Plan</span>: <span>{summary ?? "Answered"}</span>
      </div>
    );
  }
  if (status === "cancelled") {
    return (
      <div className="card card-collapsed">
        <span>Plan</span>: <span>Cancelled</span>
      </div>
    );
  }

  return (
    <div className="card plan-card">
      <div className="card-title">Proposed plan</div>
      <div className="card-plan markdown">
        <MarkdownText text={event.plan} />
      </div>
      <textarea
        aria-label="Feedback"
        aria-describedby={hintId}
        placeholder="Feedback for the agent"
        value={feedback}
        onChange={(e) => setFeedback(e.target.value)}
        onKeyDown={(e) => {
          if (e.key !== "Enter" || e.shiftKey || e.nativeEvent.isComposing || e.keyCode === 229)
            return;
          e.preventDefault();
          if (text) keepPlanning();
        }}
      />
      <div id={hintId} className="card-note">
        Enter sends this to the agent and it keeps planning. Approve does not send it.
      </div>
      <div className="card-actions">
        <button
          type="button"
          data-variant="primary"
          disabled={done}
          onClick={() => respond({ kind: "plan", approve: true })}
        >
          Approve
        </button>
        <button type="button" disabled={done} onClick={keepPlanning}>
          {text ? "Send and keep planning" : "Keep planning"}
        </button>
      </div>
    </div>
  );
}
