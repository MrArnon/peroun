import type { DiffLine } from "../api";
import { tokenCount, type WordPart, wordDiff } from "../chat/wordDiff";

export const WORD_CELL_BUDGET = 1_000_000;
const MIN_SHARED = 0.4;
const WORD_CHAR = /[\p{L}\p{N}_]/u;

export type Marked = DiffLine & { parts?: WordPart[] };

function related(parts: WordPart[]): boolean {
  let shared = 0;
  let before = 0;
  let after = 0;
  for (const p of parts) {
    if (!WORD_CHAR.test(p.text)) continue;
    if (p.kind === "same") shared += p.text.length;
    if (p.kind !== "add") before += p.text.length;
    if (p.kind !== "del") after += p.text.length;
  }
  return shared > 0 && shared >= MIN_SHARED * Math.min(before, after);
}

function side(parts: WordPart[], drop: WordPart["kind"]): WordPart[] {
  const out: WordPart[] = [];
  for (const p of parts) {
    if (p.kind === drop) continue;
    const last = out[out.length - 1];
    if (last?.kind === p.kind) last.text += p.text;
    else out.push({ ...p });
  }
  return out;
}

/** Pairs each run of removed lines with the added run right after it, line by line. */
export function pairWords(lines: DiffLine[], budget: { cells: number }): Marked[] {
  const out: Marked[] = lines.map((l) => ({ ...l }));
  let i = 0;
  while (i < out.length) {
    if (out[i].op !== "-") {
      i++;
      continue;
    }
    let d = i;
    while (d < out.length && out[d].op === "-") d++;
    let a = d;
    while (a < out.length && out[a].op === "+") a++;
    for (let k = 0; k < Math.min(d - i, a - d); k++) {
      const del = out[i + k];
      const add = out[d + k];
      budget.cells += tokenCount(del.text) * tokenCount(add.text);
      if (budget.cells > WORD_CELL_BUDGET) return out;
      const parts = wordDiff(del.text, add.text);
      if (!related(parts)) continue;
      del.parts = side(parts, "add");
      add.parts = side(parts, "del");
    }
    i = Math.max(a, d);
  }
  return out;
}
