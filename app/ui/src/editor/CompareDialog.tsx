import { useEffect, useId, useRef } from "react";
import type { FileDiff } from "../api";
import { HunkView } from "../changes/HunkView";

type QuestionProps = { text: string; choices: string[]; onChoose: (choice: string) => void };

// Escape and Cancel answer "Cancel".
export function Question({ text, choices, onChoose }: QuestionProps) {
  const title = useId();
  const box = useRef<HTMLDivElement>(null);
  useEffect(() => {
    const buttons = [...(box.current?.querySelectorAll("button") ?? [])];
    (buttons.find((b) => b.textContent === "Cancel") ?? buttons[0])?.focus();
  }, []);
  return (
    <div
      ref={box}
      className="editor-dialog"
      role="alertdialog"
      aria-modal="true"
      aria-labelledby={title}
      onKeyDown={(e) => {
        if (e.key !== "Escape") return;
        e.stopPropagation();
        onChoose("Cancel");
      }}
    >
      <p id={title}>{text}</p>
      <div className="editor-dialog-actions">
        {choices.map((choice) => (
          <button
            key={choice}
            type="button"
            className="dialog-button"
            onClick={() => onChoose(choice)}
          >
            {choice}
          </button>
        ))}
      </div>
    </div>
  );
}

type CompareProps = { diff: FileDiff | null; error: string | null; onClose: () => void };

// The file on disk against the unsaved text.
export function CompareDialog({ diff, error, onClose }: CompareProps) {
  const title = useId();
  const close = useRef<HTMLButtonElement>(null);
  useEffect(() => close.current?.focus(), []);
  return (
    <div
      className="editor-dialog editor-compare"
      role="dialog"
      aria-modal="true"
      aria-labelledby={title}
      onKeyDown={(e) => {
        if (e.key !== "Escape") return;
        e.stopPropagation();
        onClose();
      }}
    >
      <div className="editor-compare-head">
        <h2 id={title}>Changes on disk</h2>
        <button ref={close} type="button" className="dialog-button" onClick={onClose}>
          Close
        </button>
      </div>
      {error ? (
        <p role="alert">{error}</p>
      ) : !diff ? (
        <p>Comparing…</p>
      ) : diff.hunks.length === 0 ? (
        <p>No differences</p>
      ) : (
        <HunkView hunks={diff.hunks} />
      )}
    </div>
  );
}
