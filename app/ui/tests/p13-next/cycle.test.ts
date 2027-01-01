import { beforeEach, expect, test } from "vitest";
import { cycle, resetCycle } from "../../src/workspace/needYouCycle";

type Entry = { key: string; kind: "needsYou" | "finished"; since: number };

const needs = (key: string, since: number): Entry => ({ key, kind: "needsYou", since });
const done = (key: string, since: number): Entry => ({ key, kind: "finished", since });

const T = 1_893_456_000_000;

beforeEach(() => resetCycle());

test("the_order_is_needs_you_then_finished", () => {
  const entries = [
    done("f-late", 50),
    needs("n-late", 40),
    done("f-early", 5),
    needs("n-early", 30),
  ];
  const opened = [0, 1, 2, 3].map((i) => cycle(1, entries, T + i * 1_000));
  expect(opened).toEqual(["n-early", "n-late", "f-early", "f-late"]);
});

test("the_order_is_kept_within_five_seconds", () => {
  const first = [needs("a", 10), needs("b", 20), needs("c", 30)];
  expect(cycle(1, first, T)).toBe("a");
  // Fresh, these would order c, b, a.
  const moved = [needs("a", 30), needs("b", 20), needs("c", 1)];
  expect(cycle(1, moved, T + 4_000)).toBe("b");
  expect(cycle(1, moved, T + 8_000), "each press within 5 s of the last keeps it").toBe("c");
});

test("a_press_after_five_seconds_reorders", () => {
  expect(cycle(1, [needs("a", 10), needs("b", 20), needs("c", 30)], T)).toBe("a");
  const moved = [needs("a", 10), needs("b", 20), needs("c", 1)];
  expect(cycle(1, moved, T + 6_000)).toBe("c");
  expect(cycle(1, moved, T + 7_000)).toBe("a");
});

test("previous_walks_back", () => {
  const entries = [needs("a", 10), needs("b", 20), done("c", 5)];
  expect(cycle(1, entries, T)).toBe("a");
  expect(cycle(1, entries, T + 1_000)).toBe("b");
  expect(cycle(1, entries, T + 2_000)).toBe("c");
  expect(cycle(-1, entries, T + 3_000)).toBe("b");
  expect(cycle(-1, entries, T + 4_000)).toBe("a");
});

test("none_returns_null", () => {
  expect(cycle(1, [], T)).toBeNull();
  expect(cycle(-1, [], T + 1_000)).toBeNull();
  resetCycle();
  expect(cycle(-1, [], T)).toBeNull();
});
