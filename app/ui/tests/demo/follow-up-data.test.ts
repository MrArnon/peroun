import { expect, test } from "vitest";
import { READINGS, SHIPMENTS } from "../../src/demo/followUpData";
import type { FakeTable } from "../../src/demo/viewerTable";

const rows = (n: number) => Array.from({ length: n }, (_, i) => i);
const drawn = (t: FakeTable, row: number) => t.draw?.(row, false) ?? [];

test("every demo shipment has a depot, a status or a gap, and a positive weight", () => {
  for (const row of rows(SHIPMENTS.info.rows)) {
    const [, , depot, weight, status] = drawn(SHIPMENTS, row);
    expect(depot).toMatch(/^[a-z-]+$/);
    expect(Number(weight)).toBeGreaterThan(row % 10 === 7 ? 20 : 0);
    expect(status === null || /^[a-z ]+$/.test(status)).toBe(true);
  }
});

test("every demo reading stays in its range", () => {
  for (const row of rows(5_000)) {
    const [, , temperature, humidity] = drawn(READINGS, row);
    expect(Number(temperature)).toBeGreaterThanOrEqual(12);
    expect(Number(humidity)).toBeGreaterThanOrEqual(35);
  }
});
