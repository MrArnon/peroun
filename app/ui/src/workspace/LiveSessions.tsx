import type { LiveSession } from "../api";
import { lastSegment, STATUS_LABEL } from "./store";

type Props = {
  sessions: LiveSession[];
  onOpen: (key: string) => void;
  onDismiss: (key: string) => void;
};

export function LiveSessions({ sessions, onOpen, onDismiss }: Props) {
  return (
    <section className="live" aria-label="Live sessions">
      <h2>Live</h2>
      {sessions.map((s) => {
        const title = lastSegment(s.cwd);
        return (
          <div key={s.key} className="live-item">
            <button
              type="button"
              className="live-row"
              aria-label={`${title} — ${STATUS_LABEL[s.state]}`}
              onClick={() => onOpen(s.key)}
            >
              <span className={`status-dot status-${s.state}`} aria-hidden="true" />
              <span className="live-title">{title}</span>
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
