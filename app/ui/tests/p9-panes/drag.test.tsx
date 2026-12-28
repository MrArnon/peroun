import { cleanup } from "@testing-library/react";
import { afterEach, beforeEach, expect, test } from "vitest";
import { type Mounted, mountDividers } from "./harness";
import {
  drag,
  installPointerAndObserver,
  removePointerAndObserver,
  sum,
  widthsOf,
} from "./helpers";

let capture: ReturnType<typeof installPointerAndObserver>;

beforeEach(() => {
  capture = installPointerAndObserver();
});

afterEach(() => {
  cleanup();
  removePointerAndObserver();
});

// The weights the drag itself sent, or the props when it sent nothing.
function dragged(m: Mounted, n: number, fromX: number, toX: number, props: number[]): number[] {
  const mark = m.calls.length;
  drag(m.divider(n), fromX, toX);
  const sent = m.calls.slice(mark);
  const last = sent[sent.length - 1] ?? props;
  for (const c of sent) {
    expect(c).toHaveLength(props.length);
    expect(sum(c)).toBeCloseTo(props.length, 6);
  }
  return last;
}

test("dragging_moves_the_line", () => {
  const props = [1, 1];
  const m = mountDividers(props, 1000, { apply: false });
  const sizes = dragged(m, 1, 500, 600, props);
  expect(sizes[0]).toBeCloseTo(1.2, 1);
  expect(sizes[1]).toBeCloseTo(0.8, 1);
  expect(capture).toHaveBeenCalledWith(1);
});

test("panes_keep_their_minimum", () => {
  const props = [1, 1];
  const row = 1200;
  const m = mountDividers(props, row, { apply: false });
  // Each pane is 598 px; the line's centre is at 600.
  const leftAt = (requested: number) =>
    widthsOf(dragged(m, 1, 600, 600 - (598 - requested), props), row);
  const rightAt = (requested: number) =>
    widthsOf(dragged(m, 1, 600, 600 + (598 - requested), props), row);

  expect(leftAt(281)[0]).toBeCloseTo(281, 0);
  expect(leftAt(279)[0]).toBeCloseTo(280, 0);
  expect(leftAt(100)[0]).toBeCloseTo(280, 0);
  expect(rightAt(281)[1]).toBeCloseTo(281, 0);
  expect(rightAt(279)[1]).toBeCloseTo(280, 0);
  expect(rightAt(100)[1]).toBeCloseTo(280, 0);
});

test("minimum_shrinks_when_the_row_is_too_narrow", () => {
  const row = 1000;
  // Widths 123.5, 370.5, 247 and 247 px of 988; the minimum is 988 / 4 = 247.
  const props = [0.5, 1.5, 1, 1];
  const m = mountDividers(props, row, { apply: false });
  const before = widthsOf(props, row);
  const line1 = 123.5 + 2;
  const line2 = 123.5 + 4 + 370.5 + 2;

  const narrowed = widthsOf(dragged(m, 1, line1, line1 - 20, props), row);
  expect(narrowed[0]).toBeCloseTo(before[0], 0);
  expect(narrowed[1]).toBeCloseTo(before[1], 0);

  const widened = widthsOf(dragged(m, 1, line1, line1 + 20, props), row);
  expect(widened[0]).toBeCloseTo(143.5, 0);
  expect(widened[1]).toBeCloseTo(350.5, 0);
  expect(widened[2]).toBeCloseTo(before[2], 0);
  expect(widened[3]).toBeCloseTo(before[3], 0);

  const stopped = widthsOf(dragged(m, 2, line2, line2 - 200, props), row);
  expect(stopped[1]).toBeCloseTo(247, 0);
  expect(stopped[2]).toBeCloseTo(370.5, 0);
  expect(stopped[0]).toBeCloseTo(before[0], 0);
  expect(stopped[3]).toBeCloseTo(before[3], 0);

  const atMinimum = widthsOf(dragged(m, 2, line2, line2 + 50, props), row);
  expect(atMinimum[1]).toBeCloseTo(before[1], 0);
  expect(atMinimum[2]).toBeCloseTo(247, 0);
});
