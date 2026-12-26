import { useRef } from "react";
import { useModal } from "./useModal";

export function UnsavedDialog(props: {
  paths: string[];
  onSaveAll: () => void;
  onDiscard: () => void;
  onCancel: () => void;
  // Why some files could not be saved.
  blocked?: string[];
}) {
  const ref = useRef<HTMLDivElement>(null);
  useModal(ref, props.onCancel);
  const one = props.paths.length === 1;
  const title = one
    ? `Save changes to ${props.paths[0].split(/[\\/]/).pop()}?`
    : `${props.paths.length} files have unsaved changes`;
  return (
    <div className="modal-backdrop">
      <div ref={ref} role="alertdialog" aria-modal="true" aria-label={title} className="modal">
        <h2>{title}</h2>
        {props.blocked?.map((text) => (
          <p key={text} role="alert">
            {text}
          </p>
        ))}
        <div className="modal-actions">
          <button type="button" className="dialog-button" data-autofocus onClick={props.onSaveAll}>
            {one ? "Save" : "Save All"}
          </button>
          <button
            type="button"
            className="dialog-button"
            data-variant="danger"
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

export default UnsavedDialog;
