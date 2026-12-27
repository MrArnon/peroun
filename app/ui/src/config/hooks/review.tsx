import { useRef, useState } from "react";
import { ConfigDiffSlot } from "../ConfigDiffSlot";
import { configSave } from "../configApi";
import type { ConfigSaved, Preview } from "../types";
import { CONFLICT_LINE, errorText, Text } from "../view/text";

export type Make = () => Promise<Preview>;
// spent: the core has used up this preview, so the next click reviews again.
type Open = { preview: Preview; busy: boolean; outcome: string | null; spent: boolean };

const outcomeLine = (r: Exclude<ConfigSaved, { kind: "saved" }>) =>
  r.kind === "conflict"
    ? CONFLICT_LINE
    : r.kind === "cancelled"
      ? "Not saved"
      : r.problems.map((p) => `${p.path}: ${p.message}`).join("\n");

/**
 * Reviews and saves each preview in turn, then calls `onDone(true)`. A cancel ends the walk and
 * calls `onDone` unless `stay` keeps the form open and nothing was saved yet. A preview that fails
 * after a save leaves the error and a "Done" that reports the save.
 */
export function useHookReview(onDone: (saved: boolean) => void, stay = false) {
  const [open, setOpen] = useState<Open | null>(null);
  const [error, setError] = useState<string | null>(null);
  const queue = useRef<Make[]>([]);
  const saved = useRef(false);

  const show = (make: Make) =>
    make().then(
      (preview) => setOpen({ preview, busy: false, outcome: null, spent: false }),
      (e: unknown) => {
        queue.current = [];
        setOpen(null);
        setError(errorText(e));
      },
    );
  const update = (next: Partial<Open>) => setOpen((o) => o && { ...o, ...next });
  const fail = (e: unknown) => update({ busy: false, outcome: errorText(e), spent: true });

  const start = (makes: Make[]) => {
    if (queue.current.length > 0 || !makes[0]) return;
    queue.current = makes;
    setError(null);
    show(makes[0]);
  };

  const save = () => {
    const make = queue.current[0];
    if (!open || open.busy || !make) return;
    update({ busy: true });
    if (open.spent) {
      make().then((preview) => update({ preview, busy: false, outcome: null, spent: false }), fail);
      return;
    }
    const id = open.preview.previewId;
    if (id === null) return update({ busy: false });
    configSave(id).then((r) => {
      if (r.kind !== "saved")
        return update({ busy: false, outcome: outcomeLine(r), spent: r.kind !== "cancelled" });
      saved.current = true;
      queue.current = queue.current.slice(1);
      const following = queue.current[0];
      if (following) return show(following);
      setOpen(null);
      onDone(true);
    }, fail);
  };

  const cancel = () => {
    queue.current = [];
    setOpen(null);
    if (!stay || saved.current) onDone(saved.current);
  };

  const node = (
    <>
      {error !== null && (
        <p className="cfg-error" role="alert">
          <Text text={error} />
        </p>
      )}
      {error !== null && saved.current && (
        <>
          <p className="cfg-line">The changes reviewed before this one were saved</p>
          <div className="cfg-actions">
            <button type="button" className="cfg-button" onClick={() => onDone(true)}>
              Done
            </button>
          </div>
        </>
      )}
      {open && (
        <ConfigDiffSlot
          preview={open.preview}
          busy={open.busy}
          outcome={open.outcome}
          again={open.spent}
          onSave={save}
          onCancel={cancel}
        />
      )}
    </>
  );
  return { start, node };
}
