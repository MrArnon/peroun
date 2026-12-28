import type { Ref } from "react";
import { Virtuoso, type VirtuosoHandle } from "react-virtuoso";
import { visibleText } from "../../../changes/visible";
import type { Marked } from "../../../changes/wordPairs";
import { MarkedText } from "../lines";
import type { RowTools } from "../review";
import type { RunRef, SideRow } from "./model";

const KIND = { " ": "ctx", "-": "del", "+": "add" } as const;
const WORD = { ctx: null, del: "removed", add: "added" } as const;

// A line both sides hold is commented as the new line.
const keyOf = (line: Marked | null) =>
  !line ? null : line.op === "-" ? `o${line.oldNo}` : `n${line.newNo}`;

type CellProps = {
  line: Marked | null;
  old: boolean;
  run: RunRef | null;
  head: boolean;
  tools: RowTools;
  // the other side draws this line's controls
  bare?: boolean;
};

function Cell({ line, old, run, head, tools, bare }: CellProps) {
  const key = keyOf(line);
  if (!line || !key) return <div className="code-side-cell code-side-filler" />;
  const kind = KIND[line.op];
  const attrs = tools.attrs(key, run);
  return (
    <div
      {...attrs}
      tabIndex={bare ? -1 : attrs.tabIndex}
      className={`code-side-cell diff-${kind}${attrs.className}`}
    >
      <span className="code-gutter" aria-hidden="true">
        {old ? line.oldNo : line.newNo}
      </span>
      {bare ? null : tools.extra(key, run, head)}
      {WORD[kind] ? <span className="visually-hidden">{WORD[kind]}</span> : null}
      <span className="code-text">
        <MarkedText line={line} />
      </span>
    </div>
  );
}

type Props = { rows: SideRow[]; listRef: Ref<VirtuosoHandle>; tools: RowTools };

export function SideBySide({ rows, listRef, tools }: Props) {
  const item = (i: number) => {
    const row = rows[i];
    if (!row) return null;
    if (row.kind === "header") {
      return <div className="code-side-header">{visibleText(row.text)}</div>;
    }
    const left = keyOf(row.left);
    const right = keyOf(row.right);
    const run = row.ref ?? null;
    // The run's buttons go on its new side, or on the old side when nothing was added.
    const head = row.head === true;
    return (
      <>
        <div className="code-side-row">
          <Cell
            line={row.left}
            old
            run={run}
            head={head && !row.right}
            tools={tools}
            bare={left === right}
          />
          <Cell line={row.right} old={false} run={run} head={head} tools={tools} />
        </div>
        {left && left !== right ? tools.after(left) : null}
        {right ? tools.after(right) : null}
      </>
    );
  };
  return (
    <figure className="code-lines code-side" aria-label="Diff, side by side">
      <Virtuoso ref={listRef} totalCount={rows.length} itemContent={item} />
    </figure>
  );
}
