import { cleanup, fireEvent } from "@testing-library/react";
import { afterEach, beforeEach, expect, test } from "vitest";
import { mountDividers } from "./harness";
import {
  installPointerAndObserver,
  removePointerAndObserver,
  sum,
  valueNow,
  widthsOf,
} from "./helpers";

beforeEach(() => {
  installPointerAndObserver();
});

afterEach(() => {
  cleanup();
  removePointerAndObserver();
});

const expectWeights = (actual: number[], expected: number[]) => {
  expect(actual).toHaveLength(expected.length);
  for (const [i, w] of expected.entries()) expect(actual[i]).toBeCloseTo(w, 2);
};

test("divider_keys", () => {
  const row = 1000;
  const m = mountDividers([1, 1], row);
  const d = m.divider(1);
  d.focus();
  expect(valueNow(d)).toBe(50);

  fireEvent.keyDown(d, { key: "ArrowRight" });
  expect(valueNow(m.divider(1))).toBeCloseTo(52, 0);
  expectWeights(m.sizes(), [1.04, 0.96]);

  fireEvent.keyDown(m.divider(1), { key: "ArrowRight", shiftKey: true });
  expect(valueNow(m.divider(1))).toBeCloseTo(62, 0);
  expectWeights(m.sizes(), [1.24, 0.76]);

  fireEvent.keyDown(m.divider(1), { key: "ArrowLeft" });
  expect(valueNow(m.divider(1))).toBeCloseTo(60, 0);

  fireEvent.keyDown(m.divider(1), { key: "ArrowLeft", shiftKey: true });
  expect(valueNow(m.divider(1))).toBeCloseTo(50, 0);

  // Two panes of 498 px share 996; the minimum is 280.
  fireEvent.keyDown(m.divider(1), { key: "Home" });
  expect(widthsOf(m.sizes(), row)[0]).toBeCloseTo(280, 0);
  expect(valueNow(m.divider(1))).toBeCloseTo((280 / 996) * 100, 0);

  fireEvent.keyDown(m.divider(1), { key: "End" });
  expect(widthsOf(m.sizes(), row)[1]).toBeCloseTo(280, 0);
  expect(valueNow(m.divider(1))).toBeCloseTo((716 / 996) * 100, 0);

  for (const c of m.calls) expect(sum(c)).toBeCloseTo(2, 6);
});

test("double_click_and_enter_make_equal", () => {
  const entered = mountDividers([1.5, 0.5, 1], 3000);
  expect(valueNow(entered.divider(1))).toBeCloseTo(75, 0);
  fireEvent.keyDown(entered.divider(1), { key: "Enter" });
  expectWeights(entered.sizes(), [1, 1, 1]);
  expect(valueNow(entered.divider(1))).toBe(50);
  entered.unmount();

  const clicked = mountDividers([1, 0.4, 1.6], 3000);
  fireEvent.doubleClick(clicked.divider(2));
  expectWeights(clicked.sizes(), [1, 1, 1]);
  expect(valueNow(clicked.divider(2))).toBe(50);
  expect(valueNow(clicked.divider(1))).toBe(50);

  const uneven = mountDividers([2, 1], 3000);
  fireEvent.doubleClick(uneven.divider(1));
  expectWeights(uneven.sizes(), [1, 1]);
});
