import { useEffect, useRef, useState } from "react";
import type { Attachment } from "../../agent-types";
import { Icon } from "../../ui/icons";
import { PreviewSlot } from "./PreviewSlot";
import { formatBytes } from "./readImage";

type Props = { items: Attachment[]; onRemove: (a: Attachment) => void };

export function AttachmentChips({ items, onRemove }: Props) {
  const [shown, setShown] = useState<Attachment | null>(null);
  const opener = useRef<HTMLElement | null>(null);

  // A clicked button does not take focus in every webview, so focus returns here.
  useEffect(() => {
    if (shown || !opener.current) return;
    opener.current.focus();
    opener.current = null;
  }, [shown]);

  if (!items.length) return null;
  return (
    <ul className="attachment-chips" aria-label="Attachments">
      {items.map((a) => (
        <li key={a.id} className="attachment-chip">
          {a.kind === "image" ? (
            <>
              <img src={a.previewDataUrl ?? undefined} alt="" width={32} height={32} />
              <button
                type="button"
                className="attachment-name"
                title={a.name}
                aria-label={`Preview ${a.name}`}
                onClick={(e) => {
                  opener.current = e.currentTarget;
                  setShown(a);
                }}
              >
                {a.name}
              </button>
              <span className="attachment-size">{formatBytes(a.bytes)}</span>
            </>
          ) : (
            <>
              <Icon name={a.kind === "folder" ? "folder" : "file"} />
              <span className="attachment-name" title={a.name}>
                {a.name}
              </span>
            </>
          )}
          <button
            type="button"
            className="icon-button"
            aria-label={`Remove ${a.name}`}
            title={`Remove ${a.name}`}
            onClick={() => onRemove(a)}
          >
            <Icon name="close" />
          </button>
        </li>
      ))}
      {shown && <PreviewSlot attachment={shown} onClose={() => setShown(null)} />}
    </ul>
  );
}
