import { useId, useRef, useState } from "react";
import { createPortal } from "react-dom";
import { sessionMarks, setSessionMarks } from "../sessionMeta";
import { useModal } from "../useModal";

export function RenameDialog({ id, onClose }: { id: string; onClose: () => void }) {
  const ref = useRef<HTMLFormElement>(null);
  const [text, setText] = useState(() => sessionMarks(id)?.name ?? "");
  const uid = useId();
  useModal(ref, onClose);
  return createPortal(
    <div className="modal-backdrop">
      <form
        ref={ref}
        role="dialog"
        aria-modal="true"
        aria-labelledby={`${uid}t`}
        className="modal"
        onSubmit={(e) => {
          e.preventDefault();
          setSessionMarks(id, { name: text });
          onClose();
        }}
      >
        <h2 id={`${uid}t`}>Rename session</h2>
        <div className="field">
          <label htmlFor={`${uid}n`}>Session name</label>
          <input
            id={`${uid}n`}
            type="text"
            data-autofocus
            autoComplete="off"
            spellCheck={false}
            aria-describedby={`${uid}h`}
            value={text}
            onChange={(e) => setText(e.target.value)}
          />
          <p id={`${uid}h`} className="field-help">
            Leave empty to use the agent's title.
          </p>
        </div>
        <div className="modal-actions">
          <button type="button" className="dialog-button" onClick={onClose}>
            Cancel
          </button>
          <button type="submit" className="dialog-button" data-variant="primary">
            Save
          </button>
        </div>
      </form>
    </div>,
    document.body,
  );
}
