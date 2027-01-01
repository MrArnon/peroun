import { useContext, useEffect, useState } from "react";
import type { PowerView } from "./agent-types";
import { AgentBadge, AgentsContext, agentName } from "./agents/AgentBadge";
import { type IndexStatus, indexStatus, onIndexUpdated, onPowerState, powerState } from "./api";
import { Icon } from "./ui/icons";
import { osName } from "./ui/platform";

const POLL_MS = 400;

export function statusText(s: IndexStatus): string {
  if (s.indexing) return `Indexing ${s.filesDone}/${s.filesTotal}`;
  return `${s.sessions} ${s.sessions === 1 ? "session" : "sessions"}`;
}

type Props = {
  profile?: string;
  agent?: string;
  needYou?: number;
  onCycleNeedYou?: (dir: 1 | -1) => void;
  /** Opens the keep-awake setting. */
  onShowAwake?: () => void;
};

export function StatusBar({ profile, agent, needYou = 0, onCycleNeedYou, onShowAwake }: Props) {
  const { list } = useContext(AgentsContext);
  const [status, setStatus] = useState<IndexStatus | null>(null);
  const [power, setPower] = useState<PowerView | null>(null);

  useEffect(() => {
    let alive = true;
    let pushed = false;
    let off: (() => void) | undefined;
    Promise.resolve()
      .then(() => {
        if (!alive) return;
        off = onPowerState((v) => {
          pushed = true;
          setPower(v);
        });
        return powerState();
      })
      .then(
        (v) => alive && v && !pushed && setPower(v),
        () => {},
      );
    return () => {
      alive = false;
      off?.();
    };
  }, []);
  const n = power?.working ?? 0;
  const awake = `Keeping the computer awake: ${n} session${n === 1 ? "" : "s"} working`;
  const indexing = status?.indexing ?? false;

  useEffect(() => {
    let alive = true;
    const refresh = () => {
      indexStatus()
        .then((s) => alive && setStatus(s))
        .catch(() => {});
    };
    refresh();
    const off = onIndexUpdated(refresh);
    const timer = indexing ? setInterval(refresh, POLL_MS) : null;
    return () => {
      alive = false;
      off();
      if (timer) clearInterval(timer);
    };
  }, [indexing]);

  return (
    <footer className="status-bar">
      <span role="status" aria-live="polite">
        {status ? statusText(status) : ""}
        {status?.lastError ? (
          <span className="status-error" title={status.lastError}>
            {" "}
            · {status.lastError}
          </span>
        ) : null}
        {needYou > 0 ? <span className="visually-hidden">{` · ${needYou} need you`}</span> : null}
      </span>
      {power?.held && (
        <button
          type="button"
          className="status-awake"
          aria-label={awake}
          title={awake}
          onClick={onShowAwake}
        >
          <Icon name="awake" />
        </button>
      )}
      {needYou > 0 && (
        <button
          type="button"
          className="status-attention"
          title={`Show the next session that needs you (${osName() === "mac" ? "⌘⇧J" : "Ctrl+Shift+J"})`}
          onClick={() => onCycleNeedYou?.(1)}
        >
          <Icon name="warning" />
          {`${needYou} need you`}
        </button>
      )}
      <span className="status-end">
        {agent ? <AgentBadge agentId={agent} name={agentName(list, agent)} /> : null}
        {profile ? <span title="Profile">{profile}</span> : null}
      </span>
    </footer>
  );
}
