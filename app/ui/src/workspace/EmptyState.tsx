import { lazy, Suspense, useEffect, useId, useState } from "react";
import type { NodeStatus } from "../agent-types";
import { listSessions, nodeStatus, type SessionRow } from "../api";
import { visibleText } from "../changes/visible";
import { Icon } from "../ui/icons";
import { lastSegment } from "./store";

const RECENT = 5;

function useRecentSessions(): SessionRow[] {
  const [rows, setRows] = useState<SessionRow[]>([]);
  useEffect(() => {
    let alive = true;
    Promise.resolve()
      .then(() => listSessions({ repo: null, limit: RECENT, offset: 0 }))
      .then(
        (list) => {
          if (!alive || !Array.isArray(list)) return;
          const newest = [...list].sort((a, b) => (b.updatedMs ?? 0) - (a.updatedMs ?? 0));
          setRows(newest.slice(0, RECENT));
        },
        () => {},
      );
    return () => {
      alive = false;
    };
  }, []);
  return rows;
}

const NodePanel = lazy(() => import("./NodePanel"));
const URGENT = new Set<NodeStatus["state"]>(["missing", "unreadable", "tooOld", "pastEndOfLife"]);
let asked: Promise<NodeStatus | undefined> | null = null;

/** The Node panel in the start area, loaded only when Node is missing or too old. */
export function NodeStart() {
  const [status, setStatus] = useState<NodeStatus | null>(null);
  useEffect(() => {
    let alive = true;
    asked ??= Promise.resolve().then(() => nodeStatus(false));
    asked.then(
      (s) => alive && s && setStatus(s),
      () => {},
    );
    const take = (e: Event) => {
      alive = false;
      asked = null;
      setStatus((e as CustomEvent<NodeStatus>).detail);
    };
    addEventListener("peroun-node-status", take);
    return () => {
      alive = false;
      removeEventListener("peroun-node-status", take);
    };
  }, []);
  if (!status || !URGENT.has(status.state)) return null;
  return (
    <Suspense>
      <NodePanel where="start" status={status} />
    </Suspense>
  );
}

export function BrandMark() {
  return (
    <span className="empty-mark">
      <Icon name="brand" title="Peroun" />
    </span>
  );
}

export function RecentSessions({ onOpen }: { onOpen: (row: SessionRow) => void }) {
  const rows = useRecentSessions();
  const [open, setOpen] = useState(false);
  const listId = useId();
  return (
    <>
      <button
        type="button"
        className="empty-button"
        aria-expanded={open}
        aria-controls={listId}
        onClick={() => setOpen(!open)}
      >
        <Icon name="sessions" />
        Open a recent session
      </button>
      <ul id={listId} className="empty-recent" hidden={!open}>
        {open && rows.length === 0 && <li className="empty-help">No recent sessions.</li>}
        {open &&
          rows.map((row) => (
            <li key={row.id}>
              <button type="button" className="empty-recent-row" onClick={() => onOpen(row)}>
                <span className="empty-recent-title">{visibleText(row.title)}</span>
                {row.cwd && <span className="empty-recent-repo">{lastSegment(row.cwd)}</span>}
              </button>
            </li>
          ))}
      </ul>
    </>
  );
}

type Props =
  | { variant: "app"; onNewSession: () => void; onOpenRecent: (row: SessionRow) => void }
  | {
      variant: "pane";
      onNewSession: () => void;
      onOpenRecent: (row: SessionRow) => void;
      onMoveHere: () => void;
      canMoveHere: boolean;
    }
  | { variant: "history" };

export function EmptyState(props: Props) {
  if (props.variant === "history") {
    return (
      <div className="empty-state empty-history">
        <h3>No sessions yet</h3>
        <p className="empty-help">
          Sessions you start here or in a terminal show up once they are indexed.
        </p>
      </div>
    );
  }
  const app = props.variant === "app";
  return (
    <div className={app ? "empty-state empty-app" : "empty-state"}>
      {app && <BrandMark />}
      {app && (
        <p className="empty-brand" aria-hidden="true">
          Peroun
        </p>
      )}
      <h2>{app ? "No sessions open" : "This pane is empty"}</h2>
      {app && <NodeStart />}
      <p className="empty-help">
        {app
          ? "Start a session, or reopen one from your history."
          : "Start a session here, or move a tab into this pane."}
      </p>
      <div className="empty-actions">
        <button type="button" className="empty-button empty-primary" onClick={props.onNewSession}>
          <Icon name="plus" />
          New session
        </button>
        {props.variant === "pane" && (
          <button
            type="button"
            className="empty-button"
            disabled={!props.canMoveHere}
            onClick={props.onMoveHere}
          >
            <Icon name="split" />
            Move the current tab here
          </button>
        )}
        <RecentSessions onOpen={props.onOpenRecent} />
      </div>
    </div>
  );
}
