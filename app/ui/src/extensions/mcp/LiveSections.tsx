import { useEffect, useId, useState } from "react";
import type { LiveSession } from "../../api";
import { agentMcpReconnect, agentMcpToggle, extSessionsInFolder, type McpLive } from "../api";
import type { Jobs } from "../parts/jobs";
import { StatusShape } from "../parts/StatusShape";
import { lastSegment, liveStatus, STATUS } from "./status";

type FolderProps = {
  name: string;
  folder: string | null;
  /** Off in the chosen folder, by the last check. */
  offByCheck: boolean;
  rows: ReadonlyMap<string, McpLive[]>;
  agentTick: number;
  jobs: Jobs;
  askOne: (key: string) => Promise<void>;
};

export function FolderSection({
  name,
  folder,
  offByCheck,
  rows,
  agentTick,
  jobs,
  askOne,
}: FolderProps) {
  const [keys, setKeys] = useState<{ folder: string; keys: string[] } | null>(null);
  const [busy, setBusy] = useState(false);
  const why = useId();

  // biome-ignore lint/correctness/useExhaustiveDependencies: agentTick only asks again.
  useEffect(() => {
    if (folder === null) return;
    let alive = true;
    extSessionsInFolder(folder).then(
      (list) => alive && setKeys({ folder, keys: list }),
      () => alive && setKeys({ folder, keys: [] }),
    );
    return () => {
      alive = false;
    };
  }, [folder, agentTick]);

  const key = folder !== null && keys?.folder === folder ? keys.keys[0] : undefined;
  const liveRow = key ? rows.get(key)?.find((r) => r.name === name) : undefined;
  const off = liveRow ? liveRow.status === "disabled" : offByCheck;
  const label = off ? "Turn on in this folder" : "Turn off in this folder";
  const reason =
    folder === null
      ? "Choose a folder first"
      : key === undefined
        ? `Open a session in this folder to turn it ${off ? "on" : "off"}`
        : "This holds for this folder in every later session and terminal until you change it back.";

  const toggle = async () => {
    if (!key) return;
    setBusy(true);
    try {
      await agentMcpToggle(key, name, off);
      jobs.toast(off ? `Turned on ${name} in this folder` : `Turned off ${name} in this folder`);
    } catch {
      jobs.toast(`Could not turn ${name} ${off ? "on" : "off"} in this folder.`, "error");
    }
    await askOne(key);
    setBusy(false);
  };

  return (
    <div className="mcp-section-body">
      <button
        type="button"
        className="dialog-button"
        disabled={key === undefined || busy}
        aria-describedby={why}
        onClick={toggle}
      >
        {label}
      </button>
      <span id={why} className="mcp-hint">
        {reason}
      </span>
    </div>
  );
}

type SessionsProps = {
  name: string;
  sessions: LiveSession[];
  rows: ReadonlyMap<string, McpLive[]>;
  jobs: Jobs;
  askOne: (key: string) => Promise<void>;
};

export function SessionsSection({ name, sessions, rows, jobs, askOne }: SessionsProps) {
  const lines = sessions.flatMap((s) => {
    const row = rows.get(s.key)?.find((r) => r.name === name);
    return row ? [{ session: s, row }] : [];
  });

  const reconnect = async (key: string) => {
    try {
      await agentMcpReconnect(key, name);
    } catch {
      jobs.toast(`Could not reconnect ${name}.`, "error");
    }
    await askOne(key);
  };

  if (lines.length === 0) return <span className="mcp-muted">None</span>;
  return (
    <ul className="mcp-lines">
      {lines.map(({ session, row }) => {
        const status = STATUS[liveStatus(row)];
        const where = lastSegment(session.cwd);
        return (
          <li key={session.key} className="mcp-line">
            <span className="mcp-line-name" title={session.cwd}>
              {where}
            </span>
            <StatusShape kind={status.kind} text={status.text} />
            {row.error && <span className="mcp-muted">{row.error}</span>}
            <button
              type="button"
              className="dialog-button"
              aria-label={`Reconnect in ${where}`}
              onClick={() => reconnect(session.key)}
            >
              Reconnect
            </button>
          </li>
        );
      })}
    </ul>
  );
}
