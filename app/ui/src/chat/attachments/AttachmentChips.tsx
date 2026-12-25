import { useEffect, useRef, useState } from "react";
import type { Attachment } from "../../agent-types";
import { attachmentRemove } from "../../api";
import { Icon } from "../../ui/icons";
import { PreviewSlot } from "./PreviewSlot";
import { setPendingAttachments } from "./pending";
import { formatBytes } from "./readImage";

type Props = { sessionKey: string; items: Attachment[]; onEmpty: () => void };

export function AttachmentChips({ sessionKey, items, onEmpty }: Props) {
  const [shown, setShown] = useState<Attachment | null>(null);
  const opener = useRef<HTMLElement | null>(null);
  const list = useRef<HTMLUListElement>(null);

  // The removed chip took the focus with it, so it moves to a neighbour or the message box.
  const remove = (a: Attachment, i: number) => {
    const buttons = list.current?.querySelectorAll<HTMLElement>("[data-remove]");
    const next = buttons?.[i + 1] ?? buttons?.[i - 1];
    setPendingAttachments(
      sessionKey,
      items.filter((p) => p.id !== a.id),
    );
    attachmentRemove(sessionKey, a.id).catch(() => {});
    if (next) next.focus();
    else onEmpty();
  };

  // A clicked button does not take focus in every webview, so focus returns here.
  useEffect(() => {
    if (shown || !opener.current) return;
    opener.current.focus();
    opener.current = null;
  }, [shown]);

  if (!items.length) return null;
  return (
    <ul ref={list} className="attachment-chips" aria-label="Attachments">
      {items.map((a, i) => (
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
            data-remove
            aria-label={`Remove ${a.name}`}
            title={`Remove ${a.name}`}
            onClick={() => remove(a, i)}
          >
            <Icon name="close" />
          </button>
        </li>
      ))}
      {shown && <PreviewSlot attachment={shown} onClose={() => setShown(null)} />}
    </ul>
  );
}
