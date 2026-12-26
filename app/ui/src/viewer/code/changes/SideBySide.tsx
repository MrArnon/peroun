import type { Ref } from "react";
import { Virtuoso, type VirtuosoHandle } from "react-virtuoso";
import { visibleText } from "../../../changes/visible";
import type { Marked } from "../../../changes/wordPairs";
import { MarkedText } from "../lines";
import type { SideRow } from "./model";

const KIND = { " ": "ctx", "-": "del", "+": "add" } as const;
const WORD = { ctx: null, del: "removed", add: "added" } as const;

function Cell({ line, old }: { line: Marked | null; old: boolean }) {
  if (!line) return <div className="code-side-cell code-side-filler" />;
  const kind = KIND[line.op];
  return (
    <div className={`code-side-cell diff-${kind}`}>
      <span className="code-gutter" aria-hidden="true">
        {old ? line.oldNo : line.newNo}
      </span>
      {WORD[kind] ? <span className="visually-hidden">{WORD[kind]}</span> : null}
      <span className="code-text">
        <MarkedText line={line} />
      </span>
    </div>
  );
}

export function SideBySide({ rows, listRef }: { rows: SideRow[]; listRef: Ref<VirtuosoHandle> }) {
  const item = (i: number) => {
    const row = rows[i];
    if (!row) return null;
    if (row.kind === "header") {
      return <div className="code-side-header">{visibleText(row.text)}</div>;
    }
    return (
      <div className="code-side-row">
        <Cell line={row.left} old />
        <Cell line={row.right} old={false} />
      </div>
    );
  };
  return (
    <figure className="code-lines code-side" aria-label="Diff, side by side">
      <Virtuoso ref={listRef} totalCount={rows.length} itemContent={item} />
    </figure>
  );
}
