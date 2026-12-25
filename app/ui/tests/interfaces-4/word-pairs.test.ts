import { expect, test } from "vitest";
import type { DiffLine } from "../../src/api";
import { type Marked, pairWords, WORD_CELL_BUDGET } from "../../src/changes/wordPairs";

const del = (text: string, oldNo: number): DiffLine => ({ op: "-", text, oldNo, newNo: null });
const add = (text: string, newNo: number): DiffLine => ({ op: "+", text, oldNo: null, newNo });
const ctx = (text: string, no: number): DiffLine => ({ op: " ", text, oldNo: no, newNo: no });

const kinds = (line: Marked) => (line.parts ?? []).map((p) => p.kind);
const without = (line: Marked, drop: string) =>
  (line.parts ?? [])
    .filter((p) => p.kind !== drop)
    .map((p) => p.text)
    .join("");

const RELATED = [
  ctx("function fakeSum() {", 1),
  del("  const alpha = 1;", 2),
  del("  const beta = alpha + 10;", 3),
  add("  const alpha = 2;", 2),
  add("  const beta = alpha + 20;", 3),
  ctx("}", 4),
];

test("word_pairs_match_the_changes_view", () => {
  expect(WORD_CELL_BUDGET).toBe(1_000_000);

  const marked = pairWords(RELATED, { cells: 0 });
  expect(marked.map(({ op, text, oldNo, newNo }) => ({ op, text, oldNo, newNo }))).toEqual(RELATED);
  const [first, removedA, removedB, addedA, addedB, last] = marked;
  for (const line of [removedA, removedB]) {
    expect(line.parts, line.text).toBeDefined();
    expect(kinds(line), line.text).toContain("del");
    expect(without(line, "add")).toBe(line.text);
  }
  for (const line of [addedA, addedB]) {
    expect(line.parts, line.text).toBeDefined();
    expect(kinds(line), line.text).toContain("add");
    expect(without(line, "del")).toBe(line.text);
  }
  expect(kinds(first)).toEqual([]);
  expect(kinds(last)).toEqual([]);

  const unrelated = pairWords([del("alpha beta gamma", 1), add("zulu yankee xray", 1)], {
    cells: 0,
  });
  for (const line of unrelated) {
    expect(
      kinds(line).filter((k) => k === "add" || k === "del"),
      line.text,
    ).toEqual([]);
  }

  const spent = pairWords(RELATED, { cells: WORD_CELL_BUDGET });
  for (const line of spent) {
    expect(
      kinds(line).filter((k) => k === "add" || k === "del"),
      line.text,
    ).toEqual([]);
  }
});
