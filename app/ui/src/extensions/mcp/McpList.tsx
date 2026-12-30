import {
  type RefObject,
  useEffect,
  useId,
  useLayoutEffect,
  useRef,
  useState,
  useSyncExternalStore,
} from "react";
import { subscribe, problems as watched } from "../../workspace/mcpWatch";
import type { McpLive, McpServer, Scope } from "../api";
import { focusAfterDismiss } from "../parts/announce";
import { McpRow } from "./McpRow";
import { RemoveConfirm } from "./RemoveConfirm";
import { ago, badgeFor, type Check, type RemoveOutcome } from "./status";

type Props = {
  /** The folder's key; a change drops any question asked about the last folder's rows. */
  folderKey: string;
  check: Check | undefined;
  checking: boolean;
  nowMs: number;
  live: ReadonlyMap<string, McpLive[]>;
  interval: number | null;
  /** The server whose details were just left, to give its row focus back. */
  backTo: RefObject<string | null>;
  onCheck: () => void;
  onAdd: () => void;
  onInterval: (minutes: number) => void;
  onDetails: (name: string) => void;
  onSignIn: (name: string) => void;
  onRemove: (name: string, scope: Scope | null, inKeychain: boolean) => Promise<RemoveOutcome>;
};

/** backTo value that gives focus to "Add server". */
export const TOOLBAR = "\u0000toolbar";

const focusLost = () => !document.activeElement || document.activeElement === document.body;

const INTERVALS = [
  { minutes: 0, label: "Off" },
  { minutes: 5, label: "Every 5 minutes" },
  { minutes: 15, label: "Every 15 minutes" },
  { minutes: 60, label: "Every hour" },
];

type ManyProps = { message: string; onDetails: () => void; onDismiss: () => void };

function ManyScopes({ message, onDetails, onDismiss }: ManyProps) {
  const open = useRef<HTMLButtonElement>(null);
  // Shown when a job ends; a passive effect could run after the first click and take focus.
  useLayoutEffect(() => open.current?.focus(), []);
  return (
    <div
      className="mcp-confirm"
      role="alert"
      onKeyDown={(e) => {
        if (e.key === "Escape") {
          e.stopPropagation();
          onDismiss();
        }
      }}
    >
      <p>{message}</p>
      <div className="mcp-actions">
        <button ref={open} type="button" className="dialog-button" onClick={onDetails}>
          Open details
        </button>
        <button type="button" className="dialog-button" onClick={onDismiss}>
          Dismiss
        </button>
      </div>
    </div>
  );
}

export function McpList(p: Props) {
  const ids = useId();
  const names = useRef(new Map<string, HTMLButtonElement>());
  // Under problem rows the line would contradict them.
  const problems = useSyncExternalStore(subscribe, watched).length > 0;
  const add = useRef<HTMLButtonElement>(null);
  const [confirming, setConfirming] = useState<string | null>(null);
  const [scopes, setScopes] = useState<{ name: string; message: string } | null>(null);
  const [shownFolder, setShownFolder] = useState(p.folderKey);
  if (shownFolder !== p.folderKey) {
    setShownFolder(p.folderKey);
    if (confirming !== null || scopes !== null) {
      if (document.activeElement?.closest(".mcp-confirm")) p.backTo.current = TOOLBAR;
      setConfirming(null);
      setScopes(null);
    }
  }

  useEffect(() => {
    const name = p.backTo.current;
    if (name === null) return;
    p.backTo.current = null;
    (name === TOOLBAR ? add.current : names.current.get(name))?.focus();
  });

  // Reading the server would start it, and a row's recorded scope may be another server's of
  // the same name, so the row removes with no scope and the core finds the server.
  const askRemove = (s: McpServer) => {
    setScopes(null);
    setConfirming(s.name);
  };

  const rowControl = (name: string) => () => names.current.get(name) ?? add.current;

  const confirmRemove = async (s: McpServer) => {
    setConfirming(null);
    const out = await p.onRemove(s.name, null, s.inKeychain);
    if (out.kind === "manyScopes") setScopes({ name: s.name, message: out.message });
    else if (out.kind === "failed" && focusLost()) rowControl(s.name)()?.focus();
  };

  const status = p.checking
    ? "Checking…"
    : p.check && p.check.checkedAtMs > 0
      ? `Checked ${ago(p.check.checkedAtMs, p.nowMs)}`
      : "";

  return (
    <div className="mcp-panel">
      <div className="mcp-toolbar">
        <button ref={add} type="button" className="dialog-button" onClick={p.onAdd}>
          Add server
        </button>
        <button
          type="button"
          className="dialog-button"
          data-variant="primary"
          aria-describedby={`${ids}-notice`}
          aria-disabled={p.checking || undefined}
          onClick={() => !p.checking && p.onCheck()}
        >
          Check now
        </button>
      </div>
      <p id={`${ids}-notice`} className="mcp-notice">
        Checking starts every configured local server.
      </p>
      <div className="mcp-schedule">
        <span className="mcp-checked">{status}</span>
        <label className="mcp-interval">
          <span>Automatic checks</span>
          <select
            value={p.interval === null ? "" : String(p.interval)}
            disabled={p.interval === null}
            aria-describedby={`${ids}-interval`}
            onChange={(e) => p.onInterval(Number(e.target.value))}
          >
            {p.interval === null && <option value="">…</option>}
            {INTERVALS.map((i) => (
              <option key={i.minutes} value={String(i.minutes)}>
                {i.label}
              </option>
            ))}
          </select>
        </label>
      </div>
      <p id={`${ids}-interval`} className="mcp-hint">
        Turning this on lets Peroun check on its own, at this interval, while this tab is open.
      </p>
      {!p.check || p.check.checkedAtMs === 0 ? (
        !problems && (
          <p className="mcp-empty">Not checked yet. Check now lists this folder's servers.</p>
        )
      ) : p.check.servers.length === 0 ? (
        <p className="mcp-empty">No MCP servers in this folder.</p>
      ) : null}
      <ul className="mcp-rows" aria-label="MCP servers">
        {(p.check?.servers ?? []).map((s) => (
          <McpRow
            key={s.name}
            server={s}
            badge={badgeFor(s, p.live, p.check?.health ?? [])}
            checkedAtMs={p.check?.checkedAtMs ?? 0}
            nowMs={p.nowMs}
            nameRef={(el) => {
              if (el) names.current.set(s.name, el);
              else names.current.delete(s.name);
            }}
            onDetails={() => p.onDetails(s.name)}
            onSignIn={() => p.onSignIn(s.name)}
            onRemove={() => askRemove(s)}
          >
            {scopes?.name === s.name && (
              <ManyScopes
                message={scopes.message}
                onDetails={() => p.onDetails(s.name)}
                onDismiss={() => {
                  setScopes(null);
                  focusAfterDismiss(null, rowControl(s.name));
                }}
              />
            )}
            {confirming === s.name && (
              <RemoveConfirm
                name={s.name}
                onRemove={() => void confirmRemove(s)}
                onCancel={() => {
                  setConfirming(null);
                  names.current.get(s.name)?.focus();
                }}
              />
            )}
          </McpRow>
        ))}
      </ul>
    </div>
  );
}
