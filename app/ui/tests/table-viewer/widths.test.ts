import { expect, test } from "vitest";
import { columnWidths } from "../../src/viewer/table/widths";

const x = (n: number) => "x".repeat(n);

test("widths_from_the_first_rows", () => {
  expect(columnWidths(["a"], [["b"]])).toEqual([60]);
  expect(columnWidths(["a"], [[null]])).toEqual([60]);
  expect(columnWidths(["a"], [])).toEqual([60]);
  expect(columnWidths(["a"], [[x(300)]])).toEqual([400]);
  expect(columnWidths([x(300)], [["b"]])).toEqual([400]);

  const [w20] = columnWidths(["a"], [[x(20)]]);
  const [w30] = columnWidths(["a"], [[x(30)]]);
  expect(w20).toBeGreaterThan(60);
  expect(w30).toBeLessThan(400);
  expect(w30 - w20).toBeGreaterThanOrEqual(60);
  expect(w30 - w20).toBeLessThanOrEqual(90);

  expect(columnWidths(["a"], [[x(20)], [x(30)], [null], ["b"]])).toEqual([w30]);
  expect(columnWidths([x(30)], [["b"]])[0]).toBeGreaterThan(columnWidths(["a"], [["b"]])[0]);

  const widths = columnWidths(
    ["a", "b", "c"],
    [
      [x(30), null, null],
      ["b", x(300), "c"],
    ],
  );
  expect(widths).toHaveLength(3);
  expect(widths).toEqual([w30, 400, 60]);
});
