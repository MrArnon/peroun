import { useId, useRef } from "react";
import { HunkView } from "../changes/HunkView";
import { visibleText } from "../changes/visible";
import { useModal } from "../workspace/useModal";
import type { ConfigDiffProps } from "./ConfigDiffSlot";
import "./forms/review.css";
import type { Reach } from "./types";
import { CONFLICT_LINE } from "./view/text";

const CODE_LINE =
  "This change makes the agent run code or skip prompts; you will be asked to confirm it in a system dialog:";

const plural = (n: number, one: string, many: string) => `${n} ${n === 1 ? one : many}`;
const reachLine = ({ sessions, restart }: Reach) =>
  sessions === 0
    ? null
    : `Reaches ${plural(sessions, "open session", "open sessions")}${
        restart > 0 ? `; ${plural(restart, "needs", "need")} a restart` : ""
      }`;

export function ConfigDiff({
  preview,
  busy,
  outcome,
  again: spent,
  onSave,
  onCancel,
}: ConfigDiffProps) {
  const ref = useRef<HTMLDivElement>(null);
  const title = useId();
  useModal(ref, onCancel);
  const { diff, problems, warnings, commands } = preview;
  const reach = reachLine(preview.reach);
  const again = spent ?? outcome === CONFLICT_LINE;
  return (
    <div className="modal-backdrop">
      <div
        ref={ref}
        role="dialog"
        aria-modal="true"
        aria-labelledby={title}
        className="modal cfg-review"
      >
        <h2 id={title}>
          Review changes to <code>{visibleText(preview.label)}</code>
        </h2>
        <p className="cfg-review-path">
          <code>{visibleText(preview.path)}</code>
        </p>
        {diff.binary || diff.tooLarge ? (
          <p>{diff.binary ? "A binary file" : "Too large to show"}</p>
        ) : diff.hunks.length > 0 ? (
          <section aria-label={`Changes to ${visibleText(preview.label)}`}>
            <HunkView hunks={diff.hunks} />
          </section>
        ) : (
          <p>No change to the text</p>
        )}
        {problems.length > 0 && (
          <ul className="cfg-review-list" aria-label="Problems">
            {problems.map((p, i) => (
              // biome-ignore lint/suspicious/noArrayIndexKey: problems are static per preview
              <li key={i} className="cfg-error">
                <code>{visibleText(p.path)}</code> {visibleText(p.message)}
              </li>
            ))}
          </ul>
        )}
        {warnings.map((w, i) => (
          // biome-ignore lint/suspicious/noArrayIndexKey: warnings are static per preview
          <p key={i} className="cfg-warn">
            {visibleText(w)}
          </p>
        ))}
        {commands.length > 0 && (
          <>
            <p>{CODE_LINE}</p>
            <ul className="cfg-review-list" aria-label="Code changes">
              {commands.map((c, i) => (
                // biome-ignore lint/suspicious/noArrayIndexKey: commands are static per preview
                <li key={i}>
                  <code>{visibleText(c)}</code>
                </li>
              ))}
            </ul>
          </>
        )}
        {reach !== null && <p>{reach}</p>}
        {outcome !== null && (
          <p className="cfg-review-outcome" role="status">
            {visibleText(outcome)}
          </p>
        )}
        <div className="modal-actions">
          <button type="button" className="dialog-button" data-autofocus onClick={onCancel}>
            Cancel
          </button>
          <button
            type="button"
            className="dialog-button"
            data-variant="primary"
            disabled={busy || (!again && (problems.length > 0 || preview.previewId === null))}
            aria-busy={busy}
            onClick={onSave}
          >
            {again ? "Review again" : busy ? "Saving…" : "Save"}
          </button>
        </div>
      </div>
    </div>
  );
}
