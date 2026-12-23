import { expect, test } from "vitest";
import { wordDiff } from "../../src/chat/wordDiff";

const join = (parts: { text: string; kind: string }[], drop: string) =>
  parts
    .filter((p) => p.kind !== drop)
    .map((p) => p.text)
    .join("");

test("word_diff_parts_rebuild_both_sides", () => {
  const before = "the quick  brown fox";
  const after = "the slow brown dog";
  const parts = wordDiff(before, after);
  expect(join(parts, "add")).toBe(before);
  expect(join(parts, "del")).toBe(after);
  expect(parts.some((p) => p.kind === "del" && p.text === "quick")).toBe(true);
  expect(parts.some((p) => p.kind === "add" && p.text === "slow")).toBe(true);
});
