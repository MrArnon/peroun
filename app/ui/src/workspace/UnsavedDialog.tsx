import { useId, useRef, useState } from "react";
import { drop, editorFor, saveEach } from "../editor/dirty";
import { useModal } from "./useModal";

export function UnsavedDialog(props: {
  paths: string[];
  onSaveAll: () => void;
  onDiscard: () => void;
  onCancel: () => void;
  // Why some files could not be saved.
  blocked?: string[];
  saving?: boolean;
}) {
  const ref = useRef<HTMLDivElement>(null);
  const id = useId();
  useModal(ref, props.onCancel);
  const one = props.paths.length === 1;
  return (
    <div className="modal-backdrop">
      <div
        ref={ref}
        role="alertdialog"
        aria-modal="true"
        aria-labelledby={`${id}t`}
        aria-describedby={props.blocked?.length ? `${id}b` : undefined}
        className="modal"
      >
        <h2 id={`${id}t`}>
          {one
            ? `Save changes to ${props.paths[0].split(/[\\/]/).pop()}?`
            : `${props.paths.length} files have unsaved changes`}
        </h2>
        {props.blocked?.length ? (
          <div id={`${id}b`}>
            {props.blocked.map((text) => (
              <p key={text} role="alert">
                {text}
              </p>
            ))}
          </div>
        ) : null}
        <div className="modal-actions">
          <button
            type="button"
            className="dialog-button"
            data-autofocus
            disabled={props.saving}
            onClick={props.onSaveAll}
          >
            {one ? "Save" : "Save All"}
          </button>
          <button
            type="button"
            className="dialog-button"
            data-variant="danger"
            disabled={props.saving}
            onClick={props.onDiscard}
          >
            {one ? "Don't Save" : "Discard"}
          </button>
          <button type="button" className="dialog-button" onClick={props.onCancel}>
            Cancel
          </button>
        </div>
      </div>
    </div>
  );
}

export function CloseConfirm(props: {
  title: string;
  onCancel: () => void;
  onConfirm: () => void;
}) {
  const ref = useRef<HTMLDivElement>(null);
  useModal(ref, props.onCancel);
  return (
    <div className="modal-backdrop">
      <div
        ref={ref}
        role="alertdialog"
        aria-modal="true"
        aria-label="Close session?"
        className="modal"
      >
        <h2>Close session?</h2>
        <p>{`This ends the running session in ${props.title}.`}</p>
        <div className="modal-actions">
          <button type="button" className="dialog-button" data-autofocus onClick={props.onCancel}>
            Cancel
          </button>
          <button
            type="button"
            className="dialog-button"
            data-variant="danger"
            onClick={props.onConfirm}
          >
            Close session
          </button>
        </div>
      </div>
    </div>
  );
}

// Asks about `paths`; runs `done` once they are all saved or discarded, never after a cancel.
export function UnsavedGuard(props: { paths: string[]; done: () => void; onClose: () => void }) {
  const { paths, done, onClose } = props;
  const [shown, setShown] = useState<{ for: () => void; saving?: boolean; blocked?: string[] }>();
  // The request still open: a cancel or a newer request drops a save's answer.
  const open = useRef(done);
  open.current = done;
  const mine = shown?.for === done ? shown : undefined;
  return (
    <UnsavedDialog
      paths={paths}
      blocked={mine?.blocked}
      saving={mine?.saving}
      onCancel={() => {
        open.current = () => {};
        onClose();
      }}
      onDiscard={() => {
        for (const p of paths) {
          editorFor(p)?.discard();
          drop(p);
        }
        onClose();
        done();
      }}
      onSaveAll={() => {
        setShown({ for: done, saving: true });
        // A question from a covered editor could not be answered here.
        saveEach(paths, true)
          .catch(() => paths)
          .then((failed) => {
            if (open.current !== done) return;
            if (failed.length)
              return setShown({
                for: done,
                blocked: failed.map(
                  (p) => editorFor(p)?.blocked() ?? `${p.split(/[\\/]/).pop()} could not be saved`,
                ),
              });
            onClose();
            done();
          });
      }}
    />
  );
}

export default UnsavedDialog;
