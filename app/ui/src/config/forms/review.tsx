import { lazy, type ReactNode, Suspense, useRef, useState } from "react";
import { configSave } from "../configApi";
import type { ConfigSaved, Level, Preview } from "../types";
import { CONFLICT_LINE, errorText, LEVEL_WORDS, Text } from "../view/text";

// Loaded on first use, so the view, which also reviews through this hook, keeps its start-up deps.
const ConfigDiffSlot = lazy(() =>
  import("../ConfigDiffSlot").then((m) => ({ default: m.ConfigDiffSlot })),
);

// warning: the save's warning, such as backups that still hold a moved key
export type Done = (saved: boolean, itemId?: string, warning?: string | null) => void;
type Make = () => Promise<Preview>;
// spent: the core has used up this preview, so the next click reviews again.
type Open = {
  again: Make;
  preview: Preview;
  busy: boolean;
  outcome: string | null;
  spent: boolean;
};

const outcomeLine = (r: Exclude<ConfigSaved, { kind: "saved" }>) =>
  r.kind === "conflict"
    ? CONFLICT_LINE
    : r.kind === "cancelled"
      ? "Not saved"
      : r.problems.map((p) => `${p.path}: ${p.message}`).join("\n");

/** Opens the review dialog on a preview and saves through it; `again` remakes it after a conflict. */
export function useReview(onDone: Done) {
  const [open, setOpen] = useState<Open | null>(null);
  const [error, setError] = useState<string | null>(null);
  const pending = useRef(false);
  const update = (next: Partial<Open>) => setOpen((o) => o && { ...o, ...next });
  const fail = (e: unknown) => update({ busy: false, outcome: errorText(e), spent: true });

  const run = (make: Make, again: Make = make) => {
    if (pending.current) return false;
    pending.current = true;
    setError(null);
    make()
      .then(
        (preview) => setOpen({ again, preview, busy: false, outcome: null, spent: false }),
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
    if (open.spent) {
      update({ busy: true });
      open
        .again()
        .then((preview) => update({ preview, busy: false, outcome: null, spent: false }), fail);
      return;
    }
    if (id === null) return;
    update({ busy: true });
    configSave(id).then((r) => {
      if (r.kind !== "saved")
        return update({ busy: false, outcome: outcomeLine(r), spent: r.kind !== "cancelled" });
      setOpen(null);
      onDone(true, r.itemId, r.warning ?? null);
    }, fail);
  };

  const node = open && (
    <Suspense fallback={null}>
      <ConfigDiffSlot
        preview={open.preview}
        busy={open.busy}
        outcome={open.outcome}
        again={open.spent}
        onSave={save}
        onCancel={() => setOpen(null)}
      />
    </Suspense>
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
