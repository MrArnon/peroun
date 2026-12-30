import { Fragment, memo, type ReactNode, useEffect, useMemo, useRef } from "react";
import type { Hunk } from "../api";
import { visibleText } from "./visible";
import { pairWords } from "./wordPairs";

const KIND = { " ": "ctx", "-": "del", "+": "add" } as const;

export const HunkView = memo(function HunkView({
  hunks,
  resetKey = "",
  actions,
}: {
  hunks: Hunk[];
  resetKey?: string;
  // A hunk's buttons, by its index in `hunks`.
  actions?: (index: number) => ReactNode;
}) {
  const figure = useRef<HTMLElement>(null);
  const marked = useMemo(() => {
    const budget = { cells: 0 };
    return hunks.map((h) => pairWords(h.lines, budget));
  }, [hunks]);

  // biome-ignore lint/correctness/useExhaustiveDependencies: a new path or side starts at the top left
  useEffect(() => {
    const el = figure.current;
    if (!el) return;
    el.scrollLeft = 0;
    el.scrollTop = 0;
  }, [resetKey]);

  useEffect(() => {
    const el = figure.current;
    if (!el || typeof ResizeObserver === "undefined") return;
    let width: number | null = null;
    const observer = new ResizeObserver((entries) => {
      const last = entries[entries.length - 1];
      if (!last) return;
      const next = last.contentRect.width;
      if (width !== null && next !== width) el.scrollLeft = 0;
      width = next;
    });
    observer.observe(el);
    return () => observer.disconnect();
  }, []);

  return (
    // biome-ignore lint/a11y/noNoninteractiveTabindex: lets the keyboard scroll long lines
    <figure ref={figure} aria-label="Diff" className="diff changes-diff" tabIndex={0}>
      {hunks.map((h, n) => (
        // biome-ignore lint/suspicious/noArrayIndexKey: hunks are static per answer
        <Fragment key={n}>
          <div className="diff-line changes-hunk">
            <span>{visibleText(h.header)}</span>
            {actions && <span className="changes-hunk-acts">{actions(n)}</span>}
          </div>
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
