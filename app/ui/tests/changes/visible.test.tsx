import { cleanup, render } from "@testing-library/react";
import { afterEach, expect, test } from "vitest";
import { hiddenCharacters, visibleText } from "../../src/changes/visible";

afterEach(cleanup);

const show = (text: string) => render(<div>{visibleText(text)}</div>).container;
const marks = (root: Element) => [...root.querySelectorAll(".text-control")];

test("bidi_and_zero_width_are_marked", () => {
  const root = show("a\u202Eb\u200Bc");
  expect(root.textContent).toBe("a<U+202E>b<U+200B>c");
  const found = marks(root);
  expect(found.map((m) => m.textContent)).toEqual(["<U+202E>", "<U+200B>"]);
  expect(found.map((m) => m.getAttribute("title"))).toEqual([
    "Hidden character U+202E",
    "Hidden character U+200B",
  ]);
  expect(hiddenCharacters("a\u202Eb\u200Bc")).toEqual(["U+202E", "U+200B"]);
});

test("tabs_and_plain_text_stay", () => {
  const root = show("a\tb é");
  expect(root.textContent).toBe("a\tb é");
  expect(marks(root)).toHaveLength(0);
  expect(hiddenCharacters("a\tb é")).toEqual([]);
});

test("markup_is_text", () => {
  const root = show("<script>x</script>");
  expect(root.textContent).toBe("<script>x</script>");
  expect(root.querySelector("script")).toBeNull();
  expect(marks(root)).toHaveLength(0);
});
