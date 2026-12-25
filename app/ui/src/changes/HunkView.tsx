import { Fragment, memo, useMemo } from "react";
import type { Hunk } from "../api";
import { visibleText } from "./visible";
import { pairWords } from "./wordPairs";

const KIND = { " ": "ctx", "-": "del", "+": "add" } as const;

export const HunkView = memo(function HunkView({ hunks }: { hunks: Hunk[] }) {
  const marked = useMemo(() => {
    const budget = { cells: 0 };
    return hunks.map((h) => pairWords(h.lines, budget));
  }, [hunks]);
  return (
    // biome-ignore lint/a11y/noNoninteractiveTabindex: lets the keyboard scroll long lines
    <figure aria-label="Diff" className="diff changes-diff" tabIndex={0}>
      {hunks.map((h, n) => (
        // biome-ignore lint/suspicious/noArrayIndexKey: hunks are static per answer
        <Fragment key={n}>
          <div className="diff-line changes-hunk">{visibleText(h.header)}</div>
          {marked[n].map((l, i) => (
            // biome-ignore lint/suspicious/noArrayIndexKey: lines are static per answer
            <div key={i} className={`diff-line diff-${KIND[l.op]}`}>
              <span className="diff-gutter" aria-hidden="true">
                {l.oldNo ?? ""}
              </span>
              <span className="diff-gutter" aria-hidden="true">
                {l.newNo ?? ""}
              </span>
              {`${l.op} `}
              {l.parts
                ? l.parts.map((p, j) =>
                    p.kind === "same" ? (
                      // biome-ignore lint/suspicious/noArrayIndexKey: parts are static per line
                      <Fragment key={j}>{visibleText(p.text)}</Fragment>
                    ) : (
                      // biome-ignore lint/suspicious/noArrayIndexKey: parts are static per line
                      <mark key={j} data-change={p.kind}>
                        {visibleText(p.text)}
                      </mark>
                    ),
                  )
                : visibleText(l.text)}
            </div>
          ))}
        </Fragment>
      ))}
    </figure>
  );
});
