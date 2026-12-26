import { expect, test } from "vitest";
import { buildModel, type SideRow, sideRows } from "../../../src/viewer/code/changes/model";
import { add, ctx, del, diff, hunk, mixed } from "./support";

test("lines_are_classified_from_the_full_diff", () => {
  const model = buildModel(diff([hunk(mixed)]), 6);
  expect(model.kinds).toEqual([null, "added", null, "changed", null, null]);
  expect(model.added).toBe(2);
  expect(model.removed).toBe(3);
  expect(model.blocks.slice(0, 3)).toEqual([1, 3, 5]);
  expect([...model.blocks].sort((a, b) => a - b)).toEqual(model.blocks);
});

const isPair = (r: SideRow): r is Extract<SideRow, { kind: "pair" }> => r.kind === "pair";

test("side_by_side_pairs_runs_with_fillers", () => {
  const first = hunk(
    [
      ctx("same before", 1, 1),
      del("old one", 2),
      del("old two", 3),
      del("old three", 4),
      add("new one", 2),
      ctx("same after", 5, 3),
    ],
    "@@ -1,5 +1,3 @@",
  );
  const second = hunk([ctx("far context", 20, 18), add("tail add", 19)], "@@ -20 +18,2 @@");
  const rows = sideRows([first, second]);

  const headers = rows.filter((r) => r.kind === "header");
  expect(headers.map((h) => (h.kind === "header" ? h.text : ""))).toEqual([
    "@@ -1,5 +1,3 @@",
    "@@ -20 +18,2 @@",
  ]);
  const secondHeader = rows.findIndex((r) => r.kind === "header" && r.text === second.header);

  const pairs = rows.slice(0, secondHeader).filter(isPair);
  const texts = pairs.map((p) => [p.left?.text ?? null, p.right?.text ?? null]);
  expect(texts).toEqual([
    ["same before", "same before"],
    ["old one", "new one"],
    ["old two", null],
    ["old three", null],
    ["same after", "same after"],
  ]);
  expect(pairs[0].left?.oldNo).toBe(1);
  expect(pairs[0].right?.newNo).toBe(1);
  expect(pairs[4].left?.oldNo).toBe(5);
  expect(pairs[4].right?.newNo).toBe(3);

  const tail = rows.slice(secondHeader + 1).filter(isPair);
  expect(tail.map((p) => [p.left?.text ?? null, p.right?.text ?? null])).toEqual([
    ["far context", "far context"],
    [null, "tail add"],
  ]);
});
