import type { DiffLine, FileDiff, Hunk } from "../../../api";
import { type Marked, pairWords } from "../../../changes/wordPairs";
import type { WordPart } from "../../../chat/wordDiff";

export type LineKind = "added" | "changed" | null;
export type ChangeModel = {
  kinds: LineKind[];
  parts: Map<number, WordPart[]>;
  removedAt: Map<number, Marked[]>;
  blocks: number[];
  added: number;
  removed: number;
};
export type SideRow =
  { kind: "header"; text: string } | { kind: "pair"; left: Marked | null; right: Marked | null };

type Run = { start: number; dels: Marked[]; adds: Marked[]; end: number };

function runs(lines: Marked[]): Run[] {
  const out: Run[] = [];
  let i = 0;
  while (i < lines.length) {
    if (lines[i].op === " ") {
      i++;
      continue;
    }
    let d = i;
    while (d < lines.length && lines[d].op === "-") d++;
    let a = d;
    while (a < lines.length && lines[a].op === "+") a++;
    out.push({ start: i, dels: lines.slice(i, d), adds: lines.slice(d, a), end: a });
    i = a;
  }
  return out;
}

// The index of the new line a removal sits above: the next new line in the hunk, else the one
// after the previous new line, else where the hunk starts.
function nextNew(h: Hunk, lines: DiffLine[], from: number, to: number): number {
  for (let k = to; k < lines.length; k++) {
    const n = lines[k].newNo;
    if (n != null) return n - 1;
  }
  for (let k = from - 1; k >= 0; k--) {
    const n = lines[k].newNo;
    if (n != null) return n;
  }
  return h.newLines === 0 ? h.newStart : Math.max(h.newStart - 1, 0);
}

export function buildModel(diff: FileDiff, lineCount: number): ChangeModel {
  const model: ChangeModel = {
    kinds: new Array<LineKind>(lineCount).fill(null),
    parts: new Map(),
    removedAt: new Map(),
    blocks: [],
    added: 0,
    removed: 0,
  };
  const budget = { cells: 0 };
  for (const h of diff.hunks) {
    const lines = pairWords(h.lines, budget);
    for (const run of runs(lines)) {
      const kind: LineKind = run.dels.length > 0 ? "changed" : "added";
      const first = run.adds[0]?.newNo;
      const at = Math.min(
        first != null ? first - 1 : nextNew(h, lines, run.start, run.end),
        lineCount,
      );
      for (const l of run.adds) {
        const i = (l.newNo ?? 0) - 1;
        if (i < 0 || i >= lineCount) continue;
        model.kinds[i] = kind;
        if (l.parts) model.parts.set(i, l.parts);
      }
      if (run.dels.length > 0)
        model.removedAt.set(at, [...(model.removedAt.get(at) ?? []), ...run.dels]);
      if (model.blocks[model.blocks.length - 1] !== at) model.blocks.push(at);
      model.added += run.adds.length;
      model.removed += run.dels.length;
    }
  }
  model.blocks.sort((a, b) => a - b);
  return model;
}

export function sideRows(hunks: Hunk[]): SideRow[] {
  const rows: SideRow[] = [];
  const budget = { cells: 0 };
  for (const h of hunks) {
    rows.push({ kind: "header", text: h.header });
    const lines = pairWords(h.lines, budget);
    let i = 0;
    for (const run of runs(lines)) {
      for (; i < run.start; i++) rows.push({ kind: "pair", left: lines[i], right: lines[i] });
      const n = Math.max(run.dels.length, run.adds.length);
      for (let k = 0; k < n; k++) {
        rows.push({ kind: "pair", left: run.dels[k] ?? null, right: run.adds[k] ?? null });
      }
      i = run.end;
    }
    for (; i < lines.length; i++) rows.push({ kind: "pair", left: lines[i], right: lines[i] });
  }
  return rows;
}

/** Row indices where a run of changed rows starts. */
export function sideBlocks(rows: SideRow[]): number[] {
  const out: number[] = [];
  let inside = false;
  rows.forEach((r, i) => {
    const change = r.kind === "pair" && (r.left?.op !== " " || r.right?.op !== " ");
    if (change && !inside) out.push(i);
    inside = change;
  });
  return out;
}
