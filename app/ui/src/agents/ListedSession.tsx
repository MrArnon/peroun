import { useContext, useState } from "react";
import type { SessionRow } from "../api";
import { relativeTime } from "../time";
import { AgentBadge, AgentsContext, agentName, withMarks } from "./AgentBadge";
import "./agent-settings.css";

export default function ListedSession({ row, onResume }: { row: SessionRow; onResume(): void }) {
  const { list } = useContext(AgentsContext);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const agent = row.agent ?? "";
  const title = withMarks(row.title);
  const resume = () => {
    setBusy(true);
    setError(null);
    // The workspace answers with the start's promise, so a failure can show here.
    const started: unknown = onResume();
    Promise.resolve(started).then(
      () => setBusy(false),
      (e: unknown) => {
        setBusy(false);
        setError(e instanceof Error ? e.message : String(e));
      },
    );
  };
  return (
    <section className="listed-session" aria-label={title}>
      <h2>{title}</h2>
      <dl>
        <dt>Folder</dt>
        <dd>{row.cwd ? withMarks(row.cwd) : "—"}</dd>
        <dt>Last activity</dt>
        <dd>{row.updatedMs != null ? relativeTime(row.updatedMs) : "—"}</dd>
        <dt>Agent</dt>
        <dd>
          <AgentBadge agentId={agent} name={agentName(list, agent)} />
        </dd>
      </dl>
      <p className="panel-hint">This agent’s history opens by resuming the session</p>
      <button
        type="button"
        className="dialog-button"
        data-variant="primary"
        disabled={busy}
        onClick={resume}
      >
        Resume
      </button>
      {error && (
        <p role="alert" className="field-error">
          {withMarks(error)}
        </p>
      )}
    </section>
  );
}
