import { type KeyboardEvent, type RefObject, useEffect, useId, useRef } from "react";
import type { FileDiff } from "../api";
import { HunkView } from "../changes/HunkView";

const FOCUSABLE = 'button, input, select, textarea, [href], [tabindex]:not([tabindex="-1"])';

// Focus starts inside and goes back where it was, or to the text, when the dialog closes.
function useModalFocus(box: RefObject<HTMLDivElement | null>, first: () => HTMLElement | null) {
  // biome-ignore lint/correctness/useExhaustiveDependencies: once per dialog
  useEffect(() => {
    const from = document.activeElement as HTMLElement | null;
    const home = box.current?.closest(".editor-view");
    first()?.focus();
    return () => {
      const back =
        from?.isConnected && from !== document.body
          ? from
          : home?.querySelector<HTMLElement>(".cm-content");
      back?.focus();
    };
  }, []);
}

function onDialogKey(e: KeyboardEvent<HTMLDivElement>, close: () => void) {
  if (e.key === "Escape") {
    e.stopPropagation();
    close();
    return;
  }
  if (e.key !== "Tab") return;
  const items = [...e.currentTarget.querySelectorAll<HTMLElement>(FOCUSABLE)];
  if (items.length === 0) return;
  const at = items.indexOf(document.activeElement as HTMLElement);
  const next = e.shiftKey
    ? at <= 0
      ? items.length - 1
      : at - 1
    : at < 0 || at === items.length - 1
      ? 0
      : at + 1;
  e.preventDefault();
  items[next].focus();
}

type QuestionProps = { text: string; choices: string[]; onChoose: (choice: string) => void };

// Escape and Cancel answer "Cancel".
export function Question({ text, choices, onChoose }: QuestionProps) {
  const title = useId();
  const box = useRef<HTMLDivElement>(null);
  useModalFocus(box, () => {
    const buttons = [...(box.current?.querySelectorAll("button") ?? [])];
    return buttons.find((b) => b.textContent === "Cancel") ?? buttons[0] ?? null;
  });
  return (
    <div
      ref={box}
      className="editor-dialog"
      role="alertdialog"
      aria-modal="true"
      aria-labelledby={title}
      onKeyDown={(e) => onDialogKey(e, () => onChoose("Cancel"))}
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
  const box = useRef<HTMLDivElement>(null);
  const close = useRef<HTMLButtonElement>(null);
  useModalFocus(box, () => close.current);
  return (
    <div
      ref={box}
      className="editor-dialog editor-compare"
      role="dialog"
      aria-modal="true"
      aria-labelledby={title}
      onKeyDown={(e) => onDialogKey(e, onClose)}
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
