import type { Change, DiffLine, FileDiff, Hunk } from "../../../api";
import { type Marked, pairWords } from "../../../changes/wordPairs";
import type { WordPart } from "../../../chat/wordDiff";

export type LineKind = "added" | "changed" | null;
// A run the core sent as a change, with the words its buttons name it by.
export type RunRef = { change: Change; label: string };
export type ModelRun = { ref: RunRef; old: number | null; first: number | null; at: number };
export type ChangeModel = {
  kinds: LineKind[];
  parts: Map<number, WordPart[]>;
  removedAt: Map<number, Marked[]>;
  blocks: number[];
  added: number;
  removed: number;
  runs: ModelRun[];
  // the run of each line: "n<new line>" and "o<old line>"
  runOf: Map<string, RunRef>;
  old: Map<number, string>;
};
export type SideRow =
  | { kind: "header"; text: string }
  | { kind: "pair"; left: Marked | null; right: Marked | null; ref?: RunRef; head?: boolean };

export type Run = { start: number; dels: Marked[]; adds: Marked[]; end: number };

const span = (a: number, b: number) => (a === b ? `line ${a}` : `lines ${a} to ${b}`);

function label(run: Run): string {
  const adds = run.adds.map((l) => l.newNo ?? 0);
  if (adds.length > 0) return span(adds[0], adds[adds.length - 1]);
  const dels = run.dels.map((l) => l.oldNo ?? 0);
  return `removed ${span(dels[0], dels[dels.length - 1])}`;
}

/** Each run with the change the core sent for it, when it sent one. */
export function tagRuns(h: Hunk, lines: Marked[]): [Run, RunRef | null][] {
  return runs(lines).map((run, k) => {
    const change = h.changes?.[k];
    return [run, change ? { change, label: label(run) } : null];
  });
}

export function runs(lines: Marked[]): Run[] {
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
    runs: [],
    runOf: new Map(),
    old: new Map(),
  };
  const budget = { cells: 0 };
  for (const h of diff.hunks) {
    for (const l of h.lines) if (l.oldNo != null) model.old.set(l.oldNo, l.text);
    const lines = pairWords(h.lines, budget);
    for (const [run, ref] of tagRuns(h, lines)) {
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
      if (ref) {
        model.runs.push({ ref, old: run.dels[0]?.oldNo ?? null, first: first ?? null, at });
        for (const l of run.dels) model.runOf.set(`o${l.oldNo}`, ref);
        for (const l of run.adds) model.runOf.set(`n${l.newNo}`, ref);
      }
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
    for (const [run, ref] of tagRuns(h, lines)) {
      for (; i < run.start; i++) rows.push({ kind: "pair", left: lines[i], right: lines[i] });
      const n = Math.max(run.dels.length, run.adds.length);
      for (let k = 0; k < n; k++) {
        const left = run.dels[k] ?? null;
        const right = run.adds[k] ?? null;
        rows.push({ kind: "pair", left, right, ref: ref ?? undefined, head: k === 0 });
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
