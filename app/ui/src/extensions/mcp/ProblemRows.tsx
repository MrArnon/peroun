import { useId, useState, useSyncExternalStore } from "react";
import { reconnectEverywhere } from "../../workspace/mcpRecheck";
import { problems, subscribe } from "../../workspace/mcpWatch";
import type { McpServer } from "../api";
import type { Jobs } from "../parts/jobs";
import { StatusShape } from "../parts/StatusShape";
import { lastSegment, STATUS } from "./status";

type Props = {
  /** The configured servers of the folder shown, or null before its first check. */
  servers: readonly McpServer[] | null;
  jobs: Jobs;
};

export function ProblemRows({ servers, jobs }: Props) {
  const list = useSyncExternalStore(subscribe, problems);
  const [busy, setBusy] = useState<ReadonlySet<string>>(new Set());
  const title = useId();
  if (list.length === 0) return null;

  const mark = (name: string, on: boolean) =>
    setBusy((was) => {
      const next = new Set(was);
      if (on) next.add(name);
      else next.delete(name);
      return next;
    });

  const reconnect = async (name: string) => {
    if (busy.has(name)) return;
    mark(name, true);
    if (!(await reconnectEverywhere(name))) jobs.toast(`Could not reconnect ${name}.`, "error");
    mark(name, false);
  };

  return (
    <section className="mcp-problems" aria-labelledby={title}>
      <h3 id={title} className="mcp-problems-title">
        Problems in open sessions
      </h3>
      <ul className="mcp-lines">
        {list.map(({ name, status, sessions }) => {
          const shown = STATUS[status === "failed" ? "failed" : "needsAuth"];
          const added = servers !== null && !servers.some((s) => s.name === name);
          return (
            <li key={name} className="mcp-problem">
              <div className="mcp-line">
                <span className="mcp-line-name">{name}</span>
                <StatusShape kind={shown.kind} text={shown.text} />
                {added && <span className="mcp-muted">Added by a plugin or the agent</span>}
              </div>
              <ul className="mcp-lines">
                {sessions.map((s) => (
                  <li key={s.key} className="mcp-line">
                    <span title={s.cwd}>{lastSegment(s.cwd)}</span>
                    {s.error && <span className="mcp-muted">{s.error}</span>}
                  </li>
                ))}
              </ul>
              <button
                type="button"
                className="dialog-button"
                aria-label={`Reconnect ${name}`}
                aria-disabled={busy.has(name) || undefined}
                aria-busy={busy.has(name) || undefined}
                onClick={() => reconnect(name)}
              >
                Reconnect
              </button>
            </li>
          );
        })}
      </ul>
    </section>
  );
}
