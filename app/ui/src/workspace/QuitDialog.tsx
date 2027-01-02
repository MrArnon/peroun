import { useId, useRef } from "react";
import type { SessionRef } from "../agent-types";
import { useModal } from "./useModal";

export type QuitDialogProps = { sessions: SessionRef[]; onKeep: () => void; onQuit: () => void };

const SHOWN = 5;

const clock = (ms: number) => {
  const d = new Date(ms);
  return `${String(d.getHours()).padStart(2, "0")}:${String(d.getMinutes()).padStart(2, "0")}`;
};

const stateOf = (s: SessionRef) =>
  s.state === "working"
    ? "working"
    : s.state === "waiting"
      ? "needs you"
      : s.at === null
        ? "continues later"
        : `continues at ${clock(s.at)}`;

export function QuitDialog({ sessions, onKeep, onQuit }: QuitDialogProps) {
  const ref = useRef<HTMLDivElement>(null);
  const id = useId();
  useModal(ref, onKeep);
  const n = sessions.length;
  const more = n - SHOWN;
  return (
    <div className="modal-backdrop">
      <div ref={ref} role="alertdialog" aria-modal="true" aria-labelledby={id} className="modal">
        <h2 id={id}>{n === 1 ? "1 session is" : `${n} sessions are`} not finished. Quit anyway?</h2>
        <ul>
          {sessions.slice(0, SHOWN).map((s) => (
            <li key={s.key}>
              {s.name}: {stateOf(s)}
            </li>
          ))}
        </ul>
        {more > 0 ? <p>and {more} more</p> : null}
        <div className="modal-actions">
          <button
            type="button"
            className="dialog-button"
            data-autofocus
            onClick={onKeep}
            onKeyDown={(e) => {
              if (e.key !== "Enter") return;
              e.preventDefault();
              onKeep();
            }}
          >
            Keep working
          </button>
          <button type="button" className="dialog-button" data-variant="danger" onClick={onQuit}>
            Quit
          </button>
        </div>
      </div>
    </div>
  );
}

export default QuitDialog;
