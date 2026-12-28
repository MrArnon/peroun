import { Fragment, type Ref, useMemo } from "react";
import type { Hunk } from "../../../api";
import { visibleText } from "../../../changes/visible";
import { pairWords } from "../../../changes/wordPairs";
import { MarkedText } from "../lines";
import type { RowTools } from "../review";
import { type RunRef, tagRuns } from "./model";

const KIND = { " ": "ctx", "-": "del", "+": "add" } as const;
const CHANGE = ".diff-add, .diff-del";

// Comments drawn between a run's rows do not split it.
const rowBefore = (el: Element) => {
  let at = el.previousElementSibling;
  while (at?.matches(".code-review-place")) at = at.previousElementSibling;
  return at;
};

/** The first row of each run of changed rows, in order. */
export function inlineStarts(root: HTMLElement | null): HTMLElement[] {
  if (!root) return [];
  return [...root.querySelectorAll<HTMLElement>(CHANGE)].filter(
    (el) => !rowBefore(el)?.matches(CHANGE),
  );
}

type Props = { hunks: Hunk[]; rootRef: Ref<HTMLDivElement>; tools: RowTools };

export function InlineDiff({ hunks, rootRef, tools }: Props) {
  const marked = useMemo(() => {
    const budget = { cells: 0 };
    return hunks.map((h) => {
      const lines = pairWords(h.lines, budget);
      const refs: (RunRef | null)[] = lines.map(() => null);
      const heads = new Map<number, RunRef>();
      for (const [run, ref] of tagRuns(h, lines)) {
        if (!ref) continue;
        heads.set(run.start, ref);
        for (let i = run.start; i < run.end; i++) refs[i] = ref;
      }
      return { lines, refs, heads };
    });
  }, [hunks]);
  return (
    <div ref={rootRef} className="code-inline">
      {/* biome-ignore lint/a11y/noNoninteractiveTabindex: lets the keyboard scroll long lines */}
      <figure aria-label="Diff" className="diff changes-diff" tabIndex={0}>
        {hunks.map((h, n) => (
          // biome-ignore lint/suspicious/noArrayIndexKey: hunks are static per answer
          <Fragment key={n}>
            <div className="diff-line changes-hunk">{visibleText(h.header)}</div>
            {marked[n].lines.map((l, i) => {
              const key = l.op === "-" ? `o${l.oldNo}` : `n${l.newNo}`;
              const ref = marked[n].refs[i];
              const head = marked[n].heads.get(i);
              const attrs = tools.attrs(key, ref);
              return (
                // biome-ignore lint/suspicious/noArrayIndexKey: lines are static per answer
                <Fragment key={i}>
                  {head ? (
                    <div className={`diff-line code-run-head${tools.attrs("", head).className}`}>
                      {tools.extra("", head, true)}
                    </div>
                  ) : null}
                  <div {...attrs} className={`diff-line diff-${KIND[l.op]}${attrs.className}`}>
                    <span className="diff-gutter" aria-hidden="true">
                      {l.oldNo ?? ""}
                    </span>
                    <span className="diff-gutter" aria-hidden="true">
                      {l.newNo ?? ""}
                    </span>
                    {tools.extra(key, ref, false)}
                    {`${l.op} `}
                    <MarkedText line={l} />
                  </div>
                  {tools.after(key)}
                </Fragment>
              );
            })}
          </Fragment>
        ))}
      </figure>
    </div>
  );
}
