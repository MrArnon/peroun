import { useId, useState, useSyncExternalStore } from "react";
import { AUTO_AUTH_RECONNECT, reconnectEverywhere } from "../../workspace/mcpRecheck";
import { problems, subscribe } from "../../workspace/mcpWatch";
import type { McpServer } from "../api";
import type { Jobs } from "../parts/jobs";
import { StatusShape } from "../parts/StatusShape";
import { lastSegment, STATUS } from "./status";

type Props = {
  /** The configured servers of the folder shown, or null before its first check. */
  servers: readonly McpServer[] | null;
  jobs: Jobs;
  /** Opens a sign-in tab; `onEnd` hears whether its end counts as signed in. */
  onSignIn: (
    name: string,
    folder: string,
    agent: boolean,
    onEnd: (ok: boolean) => void,
  ) => Promise<void>;
};

const toggled = (was: ReadonlySet<string>, name: string, on: boolean) => {
  const next = new Set(was);
  if (on) next.add(name);
  else next.delete(name);
  return next;
};

export function ProblemRows({ servers, jobs, onSignIn }: Props) {
  const list = useSyncExternalStore(subscribe, problems);
  const [busy, setBusy] = useState<ReadonlySet<string>>(new Set());
  // Servers whose login ended without a sign-in: the agent's route comes next.
  const [viaAgent, setViaAgent] = useState<ReadonlySet<string>>(new Set());
  const title = useId();
  if (list.length === 0) return null;

  const mark = (name: string, on: boolean) => setBusy((was) => toggled(was, name, on));

  const reconnect = async (name: string) => {
    if (busy.has(name)) return;
    mark(name, true);
    if (!(await reconnectEverywhere(name))) jobs.toast(`Could not reconnect ${name}.`, "error");
    mark(name, false);
  };

  const signIn = async (name: string, folder: string) => {
    if (busy.has(name)) return;
    mark(name, true);
    await onSignIn(name, folder, viaAgent.has(name), (ok) => {
      if (!ok) setViaAgent((was) => toggled(was, name, true));
    });
    mark(name, false);
  };
  const waiting = !AUTO_AUTH_RECONNECT && list.some((p) => p.status === "needs-auth");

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
              {status === "failed" ? (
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
              ) : (
                <button
                  type="button"
                  className="dialog-button"
                  aria-label={`Sign in to ${name}${viaAgent.has(name) ? " through the agent" : ""}`}
                  aria-disabled={busy.has(name) || undefined}
                  aria-busy={busy.has(name) || undefined}
                  onClick={() => signIn(name, sessions[0]?.cwd ?? "")}
                >
                  {viaAgent.has(name) ? "Sign in through the agent" : "Sign in"}
                </button>
              )}
            </li>
          );
        })}
      </ul>
      {waiting && <p className="mcp-hint">Signed in elsewhere? Press Check now.</p>}
    </section>
  );
}
