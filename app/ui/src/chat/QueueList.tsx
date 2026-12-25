import { useEffect, useRef, useState } from "react";
import { attachmentRemove } from "../api";
import { Icon } from "../ui/icons";
import { clearQueue, type Queued, removeQueued, updateQueued, useQueue } from "./queue";

type Props = {
  sessionKey: string;
  canSend: boolean;
  onSendNext: () => void;
  editingRow: { current: string | null };
};

export function QueueList({ sessionKey: key, canSend, onSendNext, editingRow }: Props) {
  const { items, paused } = useQueue(key);
  const [editing, setEditing] = useState<{ id: string; text: string } | null>(null);
  const root = useRef<HTMLDivElement>(null);
  const back = useRef<string | null>(null);
  const editingId = editing?.id;

  useEffect(() => {
    editingRow.current = editingId ?? null;
    if (editingId) root.current?.querySelector("input")?.focus();
  }, [editingId, editingRow]);

  const release = (q: Queued | null) => {
    for (const a of q?.message.attachments ?? []) attachmentRemove(key, a.id).catch(() => {});
  };
  const toBox = () =>
    root.current
      ?.closest("section")
      ?.querySelector<HTMLElement>('textarea[aria-label="Message"]')
      ?.focus();
  // Focus goes to the next row, else the message box, before the row's buttons go.
  const drop = (q: Queued) => {
    const i = items.indexOf(q);
    const next = items[i + 1] ?? items[i - 1];
    if (next) back.current = next.id;
    else toBox();
    release(removeQueued(key, q.id));
  };
  const close = (save: boolean) => {
    if (!editing) return;
    const q = items.find((i) => i.id === editing.id);
    if (save && q && !editing.text.trim() && !q.message.attachments.length) {
      drop(q);
    } else {
      if (save) updateQueued(key, editing.id, editing.text);
      back.current = editing.id;
    }
    setEditing(null);
  };

  if (!items.length) return null;
  return (
    <div className="queue" ref={root}>
      {paused && (
        <div className="queue-paused">
          <span>Queue paused</span>
          <button
            type="button"
            disabled={!canSend || editingId === items[0].id}
            onClick={() => {
              toBox();
              onSendNext();
            }}
          >
            Send next
          </button>
          <button
            type="button"
            onClick={() => {
              toBox();
              clearQueue(key).forEach(release);
            }}
          >
            Clear
          </button>
        </div>
      )}
      <ul aria-label="Queued messages">
        {items.map((q) => {
          const text = q.message.text;
          const n = q.message.attachments.length;
          const textId = `queued-${q.id}`;
          return (
            <li key={q.id}>
              <span className="queue-tag">Queued</span>
              {editing?.id === q.id ? (
                <>
                  <input
                    aria-label="Queued message"
                    value={editing.text}
                    onChange={(e) => setEditing({ id: q.id, text: e.target.value })}
                    onKeyDown={(e) => {
                      if ((e.key === "Enter" || e.key === "Escape") && !e.nativeEvent.isComposing) {
                        e.preventDefault();
                        close(e.key === "Enter");
                      }
                    }}
                  />
                  <button type="button" onClick={() => close(true)}>
                    Save
                  </button>
                  <button type="button" onClick={() => close(false)}>
                    Cancel
                  </button>
                </>
              ) : (
                <>
                  <span className="queue-text" id={textId} title={text}>
                    {text}
                  </span>
                  {n > 0 && (
                    <span>
                      +{n} attachment{n > 1 && "s"}
                    </span>
                  )}
                  <button
                    type="button"
                    aria-label="Edit queued message"
                    aria-describedby={textId}
                    ref={(el) => {
                      if (el && back.current === q.id) {
                        back.current = null;
                        el.focus();
                      }
                    }}
                    onClick={() => setEditing({ id: q.id, text })}
                  >
                    Edit
                  </button>
                  <button
                    type="button"
                    aria-label="Remove queued message"
                    aria-describedby={textId}
                    onClick={() => drop(q)}
                  >
                    <Icon name="close" />
                  </button>
                </>
              )}
            </li>
          );
        })}
      </ul>
    </div>
  );
}
