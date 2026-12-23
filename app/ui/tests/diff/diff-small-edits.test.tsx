import { cleanup, render, screen } from "@testing-library/react";
import { afterEach, expect, test } from "vitest";
import { DiffView } from "../../src/chat/DiffView";

afterEach(cleanup);

const changed = (change: "add" | "del") =>
  [
    ...screen
      .getByRole("figure", { name: "Diff" })
      .querySelectorAll(`mark[data-change="${change}"]`),
  ].map((m) => m.textContent);

test.each([
  ["    foo(a, b)", "    foo(a, c)", "b", "c"],
  ["        x = foo(a)", "        x = foo(b)", "a", "b"],
  ["  x: 1,", "  y: 1,", "x", "y"],
])("small_edit_marks_only_changed_word: %s", (before, after, del, add) => {
  render(<DiffView oldText={before} newText={after} />);
  expect(changed("del")).toEqual([del]);
  expect(changed("add")).toEqual([add]);
});

test("unrelated_lines_sharing_only_brackets_stay_unmarked", () => {
  render(<DiffView oldText="    (alpha)" newText="    (omega)" />);
  expect(changed("del")).toEqual([]);
  expect(changed("add")).toEqual([]);
});
