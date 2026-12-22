import { useState } from "react";
import type { HookEntry } from "./reducer";

function summary(entries: HookEntry[]): string {
  const events = [...new Set(entries.map((e) => e.event))].join(", ");
  return `${entries.length} ${entries.length === 1 ? "hook" : "hooks"} ran: ${events}`;
}

function FailedHook({ entry }: { entry: HookEntry }) {
  return (
    <div className="msg msg-hook-failed">
      <div>{`${entry.name} (${entry.event}) failed`}</div>
      {entry.output && (
        <details>
          <summary>Output</summary>
          <pre className="hook-text">{entry.output}</pre>
        </details>
      )}
    </div>
  );
}

export function HooksItem({ entries, more }: { entries: HookEntry[]; more: number }) {
  const [open, setOpen] = useState(false);
  const keyed = entries.map((entry, n) => ({ entry, id: `h${n}` }));
  const ok = keyed.filter((k) => k.entry.outcome === "success");
  const failed = keyed.filter((k) => k.entry.outcome !== "success");
  return (
    <div className="hooks">
      {ok.length > 0 && (
        <div className="msg msg-hooks">
          <button
            type="button"
            className="hooks-toggle"
            aria-expanded={open}
            onClick={() => setOpen(!open)}
          >
            {summary(ok.map((k) => k.entry))}
          </button>
          {open &&
            ok.map(({ entry: e, id }) => (
              <div className="hook-entry" key={id}>
                <div>{`${e.name} (${e.event})`}</div>
                {e.context && (
                  <>
                    <div className="hook-label">Context for the agent</div>
                    <pre className="hook-text">{e.context}</pre>
                  </>
                )}
                {e.output && <pre className="hook-text">{e.output}</pre>}
              </div>
            ))}
        </div>
      )}
      {ok.map(({ entry: e, id }) =>
        e.message ? (
          <div className="msg msg-notice" key={id}>
            {e.message}
          </div>
        ) : null,
      )}
      {failed.map(({ entry, id }) => (
        <FailedHook entry={entry} key={id} />
      ))}
      {more > 0 && <div className="msg hooks-more">{`… ${more} more`}</div>}
    </div>
  );
}
