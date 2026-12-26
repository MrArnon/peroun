import type { Ref } from "react";
import type { Hunk } from "../../../api";
import { HunkView } from "../../../changes/HunkView";

const CHANGE = ".diff-add, .diff-del";

/** The first row of each run of changed rows, in order. */
export function inlineStarts(root: HTMLElement | null): HTMLElement[] {
  if (!root) return [];
  return [...root.querySelectorAll<HTMLElement>(CHANGE)].filter(
    (el) => !el.previousElementSibling?.matches(CHANGE),
  );
}

export function InlineDiff({ hunks, rootRef }: { hunks: Hunk[]; rootRef: Ref<HTMLDivElement> }) {
  return (
    <div ref={rootRef} className="code-inline">
      <HunkView hunks={hunks} />
    </div>
  );
}
