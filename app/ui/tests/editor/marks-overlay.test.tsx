import { act, cleanup, fireEvent, screen, waitFor } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import * as editorApi from "../../src/editor/editorApi";
import { markText, VISIBLE_CHARS } from "../../src/editor/marks";
import { lineMarks } from "../../src/editor/overlay";
import { buildModel } from "../../src/viewer/code/changes/model";
import * as viewerApi from "../../src/viewer/viewerApi";
import {
  add,
  cm,
  ctx,
  del,
  diff,
  docText,
  editorText,
  forgetEditors,
  hunk,
  mount,
  repoFile,
  resetMocks,
} from "./support";

vi.mock("../../src/api");
vi.mock("../../src/viewer/viewerApi");
vi.mock("../../src/editor/editorApi");
vi.mock("../../src/editor/dirty", { spy: true });
vi.mock("../../src/viewer/tokens/tokenize", async (importOriginal) => ({
  ...(await importOriginal<typeof import("../../src/viewer/tokens/tokenize")>()),
  tokenize: vi.fn(),
}));

beforeEach(resetMocks);

afterEach(() => {
  cleanup();
  forgetEditors();
});

const open = (text: string) => vi.mocked(editorApi.editorOpen).mockResolvedValue(editorText(text));
const all = (selector: string) => [...document.querySelectorAll<HTMLElement>(selector)];
const lineWith = (text: string) => {
  const line = all(".cm-content .cm-line").find((el) => el.textContent === text);
  if (!line) throw new Error(`no line "${text}"`);
  return line;
};
const precedes = (a: Node, b: Node) =>
  (a.compareDocumentPosition(b) & Node.DOCUMENT_POSITION_FOLLOWING) !== 0;

// Old: a, b, old c, d, gone e, f. New: a, added line, b, new c, d, f.
const LINES = [
  ctx("a", 1, 1),
  add("added line", 2),
  ctx("b", 2, 3),
  del("old c", 3),
  add("new c", 4),
  ctx("d", 4, 5),
  del("gone e", 5),
  ctx("f", 6, 6),
];
const TEXT = "a\nadded line\nb\nnew c\nd\nf\n";
const FULL = diff([hunk(LINES, "@@ -1,6 +1,6 @@")]);

async function withOverlay() {
  vi.mocked(viewerApi.gitFileDiffFull).mockResolvedValue(FULL);
  open(TEXT);
  const mounted = await mount({ file: repoFile() }, { until: TEXT });
  await waitFor(() => expect(all(".cm-removed-row").length).toBeGreaterThan(0));
  return mounted;
}

test("bidi_marks_are_visible", async () => {
  expect(markText(0x202e)).toBe("<U+202E>");
  expect(markText(0x200b)).toBe("<U+200B>");
  for (const ch of ["\u202E", "\u200B", "\u2066", "\uFEFF", "\u0007", "\u007F"]) {
    expect(ch.search(VISIBLE_CHARS), ch.codePointAt(0)?.toString(16)).toBe(0);
  }
  for (const ch of ["a", "\t", "é"]) expect(ch.search(VISIBLE_CHARS), ch).toBe(-1);

  const text = "left\u202Eright\nzero\u200Bwidth\n";
  open(text);
  await mount({}, { until: text });
  const marks = (label: string) =>
    all(".cm-content *").filter((el) => el.textContent === label && el.children.length === 0);
  await waitFor(() => expect(marks("<U+202E>").length).toBeGreaterThan(0));
  expect(marks("<U+200B>").length).toBeGreaterThan(0);
  expect(docText()).toBe(text);
  expect(docText()).toContain("\u202E");
  expect(docText()).not.toContain("<U+202E>");
});

test("markup_is_text", async () => {
  const text = "<script>alert(1)</script>\n\u001b[31mred\u001b[0m\n";
  open(text);
  await mount({}, { until: text });
  expect(document.querySelector("script")).toBeNull();
  expect(
    document.querySelector(".cm-content script, .cm-content img:not(.cm-widgetBuffer)"),
  ).toBeNull();
  const lines = all(".cm-content .cm-line").map((el) => el.textContent ?? "");
  expect(lines[0]).toBe("<script>alert(1)</script>");
  expect(lines[1]).toContain("[31mred");
  expect(lines[1]).toContain("<U+001B>");
  expect(docText()).toBe(text);
});

test("overlay_marks_lines_from_the_full_diff", async () => {
  await withOverlay();
  expect(viewerApi.gitFileDiffFull).toHaveBeenCalledWith("/fake/repo", "src/alpha.txt");
  expect(lineWith("added line")).toHaveClass("cm-line-added");
  expect(lineWith("new c")).toHaveClass("cm-line-changed");
  expect(lineWith("b")).not.toHaveClass("cm-line-added");
  expect(lineWith("b")).not.toHaveClass("cm-line-changed");

  for (const [selector, label] of [
    [".cm-gutter-added", "added"],
    [".cm-gutter-changed", "changed"],
    [".cm-gutter-removed", "removed"],
  ]) {
    const markers = all(selector);
    expect(markers.length, selector).toBeGreaterThan(0);
    expect(markers[0]).toHaveAttribute("aria-label", label);
  }
  expect(all(".cm-gutter-not-saved")).toHaveLength(0);

  const row = all(".cm-removed-row").find((el) => (el.textContent ?? "").includes("gone e"));
  if (!row) throw new Error("no removed row for gone e");
  expect(row.textContent).toContain("removed");
  expect(row.closest('[contenteditable="false"]')).not.toBeNull();
  expect(precedes(lineWith("d"), row)).toBe(true);
  expect(precedes(row, lineWith("f"))).toBe(true);
  expect(docText()).toBe(TEXT);
  expect(docText()).not.toContain("gone e");
});

test("edited_lines_get_the_not_saved_mark", async () => {
  const model = buildModel(FULL, 6);
  expect(lineMarks(model, new Set(), 6)).toEqual([null, "added", null, "changed", null, null]);
  expect(lineMarks(model, new Set([1, 4]), 6)).toEqual([
    null,
    "notSaved",
    null,
    "changed",
    "notSaved",
    null,
  ]);

  await withOverlay();
  expect(all(".cm-gutter-added")).toHaveLength(1);
  act(() => {
    const view = cm();
    view.dispatch({ changes: { from: view.state.doc.line(2).to, insert: " typed" } });
  });
  await waitFor(() => expect(all(".cm-gutter-not-saved")).toHaveLength(1));
  expect(all(".cm-gutter-not-saved")[0]).toHaveAttribute("aria-label", "not saved");
  expect(all(".cm-gutter-added")).toHaveLength(0);
  expect(lineWith("added line typed")).not.toHaveClass("cm-line-added");
  expect(all(".cm-gutter-changed")).toHaveLength(1);
  expect(lineWith("new c")).toHaveClass("cm-line-changed");
});

test("hide_removed_lines_folds_the_widgets", async () => {
  await withOverlay();
  const toggle = screen.getByRole("button", { name: /^Hide removed lines/ });
  expect(toggle).toHaveAttribute("aria-pressed", "false");
  const rows = all(".cm-removed-row").length;

  fireEvent.click(toggle);
  await waitFor(() => expect(all(".cm-removed-row")).toHaveLength(0));
  expect(toggle).toHaveAttribute("aria-pressed", "true");
  expect(all(".cm-gutter-removed").length).toBeGreaterThan(0);
  expect(docText()).toBe(TEXT);

  fireEvent.click(toggle);
  await waitFor(() => expect(all(".cm-removed-row")).toHaveLength(rows));
  expect(toggle).toHaveAttribute("aria-pressed", "false");
});
