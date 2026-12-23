import { cleanup, render, screen } from "@testing-library/react";
import { afterEach, expect, test } from "vitest";
import { DiffView } from "../../src/chat/DiffView";

afterEach(cleanup);

const marks = () => screen.getByRole("figure", { name: "Diff" }).querySelectorAll("mark");

test("unrelated_lines_sharing_only_punctuation_get_no_marks", () => {
  render(<DiffView oldText="foo(bar)" newText="baz(qux)" />);
  expect(marks()).toHaveLength(0);
  render(<DiffView oldText="alpha beta" newText="gamma delta" />);
  expect(screen.getAllByRole("figure", { name: "Diff" })[1].querySelectorAll("mark")).toHaveLength(
    0,
  );
});

test("related_lines_still_get_marks", () => {
  render(<DiffView oldText="the quick fox" newText="the slow fox" />);
  expect(marks().length).toBeGreaterThan(0);
});

test("pairs_beyond_the_word_budget_get_line_tints_only", () => {
  const word = (i: number) => Array.from({ length: 200 }, (_, k) => `w${i}x${k}`).join(" ");
  const oldText = Array.from({ length: 40 }, (_, i) => `${word(i)} old`).join("\n");
  const newText = Array.from({ length: 40 }, (_, i) => `${word(i)} new`).join("\n");
  render(<DiffView oldText={oldText} newText={newText} />);
  const fig = screen.getByRole("figure", { name: "Diff" });
  const del = [...fig.querySelectorAll('[data-kind="del"]')];
  expect(del).toHaveLength(40);
  expect(del[0].querySelectorAll("mark").length).toBeGreaterThan(0);
  expect(del[39].querySelectorAll("mark")).toHaveLength(0);
});
