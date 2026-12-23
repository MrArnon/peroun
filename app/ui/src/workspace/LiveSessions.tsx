import type { LiveSession } from "../api";
import { AttentionMarker } from "./AttentionMarker";
import { ATTENTION_LABEL, type Attention } from "./attention";
import { lastSegment, STATUS_LABEL } from "./store";

type Props = {
  sessions: LiveSession[];
  attention: Readonly<Record<string, Attention>>;
  onOpen: (key: string) => void;
  onDismiss: (key: string) => void;
};

export function LiveSessions({ sessions, attention, onOpen, onDismiss }: Props) {
  return (
    <section className="live" aria-label="Live sessions">
      <h2>Live</h2>
      {sessions.length === 0 && <p className="live-empty">No live sessions</p>}
      {sessions.map((s) => {
        const title = lastSegment(s.cwd);
        const mark = attention[s.key];
        const markId = `live-mark-${s.key}`;
        const status = STATUS_LABEL[s.state];
        // The label already says the state; a marker with the same word would repeat it.
        const describe = mark && ATTENTION_LABEL[mark] !== status;
        return (
          <div key={s.key} className="live-item">
            <button
              type="button"
              className="live-row"
              aria-label={`${title} — ${status}`}
              aria-describedby={describe ? markId : undefined}
              onClick={() => onOpen(s.key)}
            >
              <span className={`status-dot status-${s.state}`} aria-hidden="true" />
              <span className="live-title">{title}</span>
              {mark ? (
                <AttentionMarker id={markId} state={mark} />
              ) : (
                <span className="live-state">{status}</span>
              )}
            </button>
            {s.state === "closed" && (
              <button
                type="button"
                aria-label={`Dismiss ${title}`}
                onClick={() => onDismiss(s.key)}
              >
                ×
              </button>
            )}
          </div>
        );
      })}
    </section>
  );
}
