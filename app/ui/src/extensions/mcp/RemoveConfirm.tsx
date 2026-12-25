import { useEffect, useId, useRef } from "react";

type Props = { name: string; onRemove: () => void; onCancel: () => void };

export function RemoveConfirm({ name, onRemove, onCancel }: Props) {
  const cancel = useRef<HTMLButtonElement>(null);
  const title = useId();
  const body = useId();
  useEffect(() => cancel.current?.focus(), []);
  return (
    <div
      className="mcp-confirm"
      role="alertdialog"
      aria-labelledby={title}
      aria-describedby={body}
      onKeyDown={(e) => {
        if (e.key === "Escape") {
          e.stopPropagation();
          onCancel();
        }
      }}
    >
      <p id={title} className="mcp-confirm-title">
        Remove {name}?
      </p>
      <p id={body}>Sessions started after this will not have it.</p>
      <div className="mcp-actions">
        <button type="button" className="dialog-button" data-variant="danger" onClick={onRemove}>
          Remove
        </button>
        <button ref={cancel} type="button" className="dialog-button" onClick={onCancel}>
          Cancel
        </button>
      </div>
    </div>
  );
}
