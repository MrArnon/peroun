import { useCallback, useEffect, useRef, useState } from "react";
import { withMarks } from "../../changes/visible";
import { configDeleted, configRestoreDeleted } from "../configApi";
import { useReview } from "../forms/review";
import type { DeletedFile } from "../types";
import { Code, errorText, LEVEL_WORDS, sizeText, Text } from "./text";

/** Files deleted since their backups were kept; a backup restores through the review. */
export function DeletedFiles({ onSaved }: { onSaved(): void }) {
  const [list, setList] = useState<DeletedFile[] | null>(null);
  const [error, setError] = useState<string | null>(null);
  const load = useCallback(() => {
    setError(null);
    configDeleted().then(setList, (e: unknown) => setError(errorText(e)));
  }, []);
  useEffect(() => load(), [load]);
  // A restored file leaves the list, and the dialog's opener with it.
  const listEl = useRef<HTMLUListElement>(null);
  const emptyEl = useRef<HTMLParagraphElement>(null);
  const rescue = useRef(false);
  useEffect(() => {
    if (!rescue.current || list === null) return;
    rescue.current = false;
    const now = document.activeElement;
    if (now && now !== document.body && now.isConnected) return;
    (listEl.current ?? emptyEl.current)?.focus();
  }, [list]);
  const review = useReview((saved) => {
    if (!saved) return;
    rescue.current = true;
    load();
    onSaved();
  });

  return (
    <div className="cfg-form">
      {list === null ? (
        error === null && <p role="status">Reading deleted files…</p>
      ) : list.length === 0 ? (
        <p className="cfg-line" tabIndex={-1} ref={emptyEl}>
          No deleted files with backups
        </p>
      ) : (
        <ul className="cfg-files" aria-label="Deleted files" tabIndex={-1} ref={listEl}>
          {list.map((f) => (
            <li key={f.id} className="cfg-file">
              <Code text={f.label} /> <span className="cfg-level-word">{LEVEL_WORDS[f.level]}</span>
              <p className="cfg-line">
                <Code text={f.path} />
              </p>
              <ul className="cfg-list" aria-label={`Backups of ${withMarks(f.label)}`}>
                {[...f.backups]
                  .sort((a, b) => b.ms - a.ms)
                  .map((b) => {
                    const time = new Date(b.ms).toLocaleString();
                    return (
                      <li key={b.id} className="cfg-list-row">
                        <span>{time}</span> <span className="cfg-count">{sizeText(b.bytes)}</span>
                        <button
                          type="button"
                          className="cfg-button"
                          aria-label={`Review restore of the backup from ${time}`}
                          onClick={() => review.run(() => configRestoreDeleted(f.id, b.id))}
                        >
                          Review restore
                        </button>
                      </li>
                    );
                  })}
              </ul>
            </li>
          ))}
        </ul>
      )}
      {(error ?? review.error) !== null && (
        <p className="cfg-error" role="alert">
          <Text text={(error ?? review.error) as string} />
        </p>
      )}
      {review.node}
    </div>
  );
}
