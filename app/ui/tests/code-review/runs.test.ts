import { expect, test } from "vitest";
import { pairWords } from "../../src/changes/wordPairs";
import { runs } from "../../src/viewer/code/changes/model";
import { fixture, fixtureNames } from "./support";

test("runs_match_the_core", () => {
  const names = fixtureNames();
  expect(names).toEqual(
    expect.arrayContaining(["added", "crlf", "first-last", "no-eol", "one-apart", "three"]),
  );
  let hunks = 0;
  for (const name of names) {
    for (const h of fixture(name).hunks) {
      hunks++;
      const found = runs(pairWords(h.lines, { cells: 0 })).map((r) => ({
        index: r.start,
        removed: r.dels.length,
        added: r.adds.length,
      }));
      const recorded = h.changes.map(({ index, removed, added }) => ({ index, removed, added }));
      expect(found, `${name} ${h.header}`).toEqual(recorded);
      for (const r of runs(pairWords(h.lines, { cells: 0 }))) {
        expect(
          r.dels.every((l) => l.op === "-"),
          name,
        ).toBe(true);
        expect(
          r.adds.every((l) => l.op === "+"),
          name,
        ).toBe(true);
      }
    }
  }
  expect(hunks).toBeGreaterThanOrEqual(7);
  expect(fixture("three").hunks[0].changes).toHaveLength(3);
});
