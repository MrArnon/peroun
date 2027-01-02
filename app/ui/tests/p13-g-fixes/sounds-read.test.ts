import { afterEach, expect, test } from "vitest";
import { SOUNDS_KEY, sounds } from "../../src/notify";

afterEach(() => localStorage.clear());

test("only_the_three_boolean_ticks_are_read", () => {
  localStorage.setItem(
    SOUNDS_KEY,
    JSON.stringify({ needsYou: "yes", finished: true, fakeKind: true, failed: 0 }),
  );
  expect(sounds()).toEqual({ needsYou: true, finished: true, failed: true });
});

test("a_broken_value_gives_the_defaults", () => {
  localStorage.setItem(SOUNDS_KEY, "null");
  expect(sounds()).toEqual({ needsYou: true, finished: false, failed: true });
  localStorage.setItem(SOUNDS_KEY, "{not json");
  expect(sounds()).toEqual({ needsYou: true, finished: false, failed: true });
});
