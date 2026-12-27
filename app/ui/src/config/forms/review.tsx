import { type ReactNode, useRef, useState } from "react";
import { ConfigDiffSlot } from "../ConfigDiffSlot";
import { configSave } from "../configApi";
import type { ConfigSaved, Level, Preview } from "../types";
import { errorText, LEVEL_WORDS, Text } from "../view/text";

// ConfigDiff offers "Review again" for this line, and its Save then asks for a new preview.
const CONFLICT_LINE = "The file changed since it was read; review it again";

export type Done = (saved: boolean, itemId?: string) => void;
type Make = () => Promise<Preview>;
type Open = { make: Make; preview: Preview; busy: boolean; outcome: string | null };

const outcomeLine = (r: Exclude<ConfigSaved, { kind: "saved" }>) =>
  r.kind === "conflict"
    ? CONFLICT_LINE
    : r.kind === "cancelled"
      ? "Not saved"
      : r.problems.map((p) => `${p.path}: ${p.message}`).join("\n");

/** Opens the review dialog on a preview and saves through it. */
export function useReview(onDone: Done) {
  const [open, setOpen] = useState<Open | null>(null);
  const [error, setError] = useState<string | null>(null);
  const pending = useRef(false);
  const update = (next: Partial<Open>) => setOpen((o) => o && { ...o, ...next });
  const fail = (e: unknown) => update({ busy: false, outcome: errorText(e) });

  const run = (make: Make) => {
    if (pending.current) return false;
    pending.current = true;
    setError(null);
    make()
      .then(
        (preview) => setOpen({ make, preview, busy: false, outcome: null }),
        (e: unknown) => setError(errorText(e)),
      )
      .finally(() => {
        pending.current = false;
      });
    return true;
  };

  const save = () => {
    if (!open || open.busy) return;
    const id = open.preview.previewId;
    if (open.outcome === CONFLICT_LINE) {
      update({ busy: true });
      open.make().then((preview) => update({ preview, busy: false, outcome: null }), fail);
      return;
    }
    if (id === null) return;
    update({ busy: true });
    configSave(id).then((r) => {
      if (r.kind !== "saved") return update({ busy: false, outcome: outcomeLine(r) });
      setOpen(null);
      onDone(true, r.itemId);
    }, fail);
  };

  const node = open && (
    <ConfigDiffSlot
      preview={open.preview}
      busy={open.busy}
      outcome={open.outcome}
      onSave={save}
      onCancel={() => setOpen(null)}
    />
  );
  return { run, node, error };
}

type Review = ReturnType<typeof useReview>;

export function ReviewBar({
  review,
  disabled,
  onReview,
  children,
}: {
  review: Review;
  disabled: boolean;
  onReview(): void;
  children?: ReactNode;
}) {
  return (
    <>
      {review.error !== null && (
        <p className="cfg-error" role="alert">
          <Text text={review.error} />
        </p>
      )}
      <div className="cfg-actions">
        {children}
        <button
          type="button"
          className="cfg-button"
          disabled={disabled}
          onClick={() => !disabled && onReview()}
        >
          Review
        </button>
      </div>
      {review.node}
    </>
  );
}

export function LevelSelect({
  levels,
  level,
  onChange,
}: {
  levels: Level[];
  level: Level | undefined;
  onChange(level: Level): void;
}) {
  return (
    <label className="cfg-field">
      <span>Level</span>
      <select aria-label="Level" value={level} onChange={(e) => onChange(e.target.value as Level)}>
        {levels.map((l) => (
          <option key={l} value={l}>
            {LEVEL_WORDS[l]}
          </option>
        ))}
      </select>
    </label>
  );
}
