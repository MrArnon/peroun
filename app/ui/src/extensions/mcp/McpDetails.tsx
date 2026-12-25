import { useEffect, useRef, useState } from "react";
import {
  extMcpGet,
  type HealthCommand,
  type HealthResult,
  type McpServerDetails,
  type Scope,
} from "../api";
import { DetailsFrame } from "../parts/DetailsFrame";
import type { Jobs } from "../parts/jobs";
import { StatusShape } from "../parts/StatusShape";
import { HealthSection } from "./HealthSection";
import { FolderSection, SessionsSection } from "./LiveSections";
import { RemoveConfirm } from "./RemoveConfirm";
import { type Badge, knownStatus, SCOPE_PHRASE, STATUS, TRANSPORT } from "./status";
import type { Live } from "./useLive";

export const WARNING =
  "Details check this server: a local server is started, a remote one is contacted.";

type Props = {
  name: string;
  folder: string | null;
  jobs: Jobs;
  badge: Badge | null;
  offByCheck: boolean;
  live: Live;
  command: HealthCommand | undefined;
  health: HealthResult | undefined;
  nowMs: number;
  onCommand: (command: HealthCommand | null) => void;
  onSignIn: () => void;
  /** `folder` is the one the details were read for. */
  onRemove: (scope: Scope, inKeychain: boolean, folder: string | null) => void;
  onBack: () => void;
  focusOnOpen?: boolean;
};

type Read =
  | { state: "reading" }
  | { state: "read"; details: McpServerDetails }
  | { state: "failed"; message: string };

const REMOVABLE: readonly string[] = ["user", "project", "local"];

function Names({ names, kept }: { names: string[]; kept: boolean }) {
  if (names.length === 0) return <span className="mcp-muted">None</span>;
  const where = kept ? "•••• in the keychain" : "•••• in the agent's config file";
  return (
    <ul className="mcp-lines">
      {names.map((n) => (
        <li key={n} className="mcp-line">
          <span className="mcp-mono">{n}</span>
          <span className="mcp-muted">{where}</span>
        </li>
      ))}
    </ul>
  );
}

export function McpDetails(props: Props) {
  const { name, folder, jobs, badge, live } = props;
  const [read, setRead] = useState<Read>({ state: "reading" });
  const [confirming, setConfirming] = useState(false);
  const removeButton = useRef<HTMLButtonElement>(null);
  const mounted = useRef(true);
  const started = useRef(false);
  const readFor = useRef(folder);

  useEffect(() => {
    mounted.current = true;
    return () => {
      mounted.current = false;
    };
  }, []);

  // Reading the server checks it, so it runs once per opening, after the warning is shown.
  useEffect(() => {
    if (started.current) return;
    started.current = true;
    jobs
      .run<McpServerDetails>(() => extMcpGet(name, readFor.current))
      .then((out) => {
        if (!mounted.current) return;
        setRead(
          out.ok
            ? { state: "read", details: out.result }
            : { state: "failed", message: out.error.message },
        );
      });
  }, [jobs, name]);

  const details = read.state === "read" ? read.details : null;
  const known = details?.status ? knownStatus(details.status) : null;
  const status = badge ?? (known ? { ...STATUS[known], status: known } : null);
  const web = details ? details.transport === "http" || details.transport === "sse" : false;
  const removable = details !== null && !details.readOnly && REMOVABLE.includes(details.scope);

  const remove = () => {
    if (!details) return;
    setConfirming(false);
    props.onRemove(details.scope as Scope, details.inKeychain, readFor.current);
  };

  return (
    <DetailsFrame
      title={name}
      backLabel="Back to MCP servers"
      onBack={props.onBack}
      focusOnOpen={props.focusOnOpen}
    >
      <p className="mcp-warning">{WARNING}</p>
      {read.state === "reading" && <p className="mcp-muted">Reading the server…</p>}
      {read.state === "failed" && (
        <p className="mcp-error" role="alert">
          {read.message}
        </p>
      )}
      {details && (
        <p className="mcp-mono mcp-target-full">
          {TRANSPORT[details.transport]} ·{" "}
          {details.url ?? [details.command ?? "", ...details.args].join(" ").trim()}
        </p>
      )}
      <dl className="mcp-facts">
        {details && (
          <>
            <dt>Scope</dt>
            <dd>{SCOPE_PHRASE[details.scope]}</dd>
          </>
        )}
        {status && (
          <>
            <dt>Status</dt>
            <dd className="mcp-section-body">
              <StatusShape kind={status.kind} text={status.text} />
              {status.status === "needsAuth" && !details?.readOnly && (
                <button type="button" className="dialog-button" onClick={props.onSignIn}>
                  Sign in in a terminal
                </button>
              )}
            </dd>
          </>
        )}
        {details && (!web || details.envNames.length > 0) && (
          <>
            <dt>Environment</dt>
            <dd>
              <Names names={details.envNames} kept={details.inKeychain} />
            </dd>
          </>
        )}
        {details && (web || details.headerNames.length > 0) && (
          <>
            <dt>Headers</dt>
            <dd>
              <Names names={details.headerNames} kept={details.inKeychain} />
            </dd>
          </>
        )}
        <dt>Health command</dt>
        <dd>
          <HealthSection
            server={name}
            command={props.command}
            result={props.health}
            nowMs={props.nowMs}
            jobs={jobs}
            onCommand={props.onCommand}
          />
        </dd>
        <dt>This folder</dt>
        <dd>
          <FolderSection
            name={name}
            folder={folder}
            offByCheck={props.offByCheck}
            rows={live.rows}
            agentTick={live.agentTick}
            jobs={jobs}
            askOne={live.askOne}
          />
        </dd>
        <dt>Open sessions</dt>
        <dd>
          <SessionsSection
            name={name}
            sessions={live.sessions}
            rows={live.rows}
            jobs={jobs}
            askOne={live.askOne}
          />
        </dd>
      </dl>
      {removable &&
        (confirming ? (
          <RemoveConfirm
            name={name}
            onRemove={remove}
            onCancel={() => {
              setConfirming(false);
              requestAnimationFrame(() => removeButton.current?.focus());
            }}
          />
        ) : (
          <button
            ref={removeButton}
            type="button"
            className="dialog-button"
            data-variant="danger"
            onClick={() => setConfirming(true)}
          >
            Remove server…
          </button>
        ))}
    </DetailsFrame>
  );
}
