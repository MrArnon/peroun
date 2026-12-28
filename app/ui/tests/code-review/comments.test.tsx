import { cleanup, fireEvent, screen, waitFor, within } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import * as api from "../../src/api";
import * as viewerApi from "../../src/viewer/viewerApi";
import { mockVirtuoso } from "../helpers/virtuoso";
import {
  addComment,
  answerWith,
  bar,
  cards,
  content,
  copyReview,
  diff,
  field,
  focusLine,
  gutterCell,
  installClipboard,
  key,
  MAIN,
  mount,
  numbered,
  openComment,
  repoFile,
  resetMocks,
  selectLines,
  submit,
  textCell,
  write,
} from "./support";

vi.mock("../../src/api", async (importOriginal) => {
  const actual = await importOriginal<Record<string, unknown>>();
  const out: Record<string, unknown> = { ...actual, gitFileDiff: vi.fn() };
  for (const [name, value] of Object.entries(actual)) {
    if (/^agent/.test(name) && typeof value === "function") out[name] = vi.fn();
  }
  return out;
});
vi.mock("../../src/viewer/viewerApi", async (importOriginal) => ({
  ...(await importOriginal<typeof import("../../src/viewer/viewerApi")>()),
  viewerText: vi.fn(),
  viewerStat: vi.fn(),
  gitFileDiffFull: vi.fn(),
  viewerChangeRevert: vi.fn(),
}));
vi.mock("../../src/editor/editorApi", async (importOriginal) => ({
  ...(await importOriginal<typeof import("../../src/editor/editorApi")>()),
  editorSave: vi.fn(),
}));
vi.mock("../../src/viewer/tokens/tokenize", async (importOriginal) => ({
  ...(await importOriginal<typeof import("../../src/viewer/tokens/tokenize")>()),
  tokenize: vi.fn((text: string) =>
    Promise.resolve(text.split("\n").map((t) => [{ text: t, type: null }])),
  ),
}));

const virtuoso = mockVirtuoso();
let clipboard: ReturnType<typeof installClipboard>;

beforeEach(() => {
  resetMocks();
  virtuoso.setRange(0, 999);
  clipboard = installClipboard();
});

afterEach(cleanup);

const cardWith = (text: string) => {
  const card = cards().find((c) => (c.textContent ?? "").includes(text));
  if (!card) throw new Error(`no card with ${text}`);
  return card;
};

// The smallest element around line n's gutter number that also holds the line's text.
const rowOf = (n: number, text: string): HTMLElement => {
  let at: HTMLElement | null = gutterCell(n);
  while (at && !(at.textContent ?? "").includes(text)) at = at.parentElement;
  if (!at) throw new Error(`no row for line ${n}`);
  return at;
};
const speechMarks = (row: HTMLElement) =>
  [...row.querySelectorAll<HTMLElement>("*")].filter(
    (el) =>
      /comment|speech/i.test(el.getAttribute("class") ?? "") &&
      el.closest('[role="listitem"], form') === null &&
      el.querySelector('[role="listitem"], form') === null,
  );

test("comment_on_a_line_and_a_range", async () => {
  const file = repoFile();
  answerWith(file, MAIN);
  await mount(file);
  await textCell("bravo");

  let form = await openComment("bravo");
  write(form, "fake line note");
  fireEvent.keyDown(field(form), { key: "Enter", code: "Enter", ctrlKey: true });
  await waitFor(() => expect(cards()).toHaveLength(1));

  form = await openComment("alpha");
  write(form, "fake meta note");
  fireEvent.keyDown(field(form), { key: "Enter", code: "Enter", metaKey: true });
  await waitFor(() => expect(cards()).toHaveLength(2));

  form = await openComment("filler 3");
  write(form, "fake cancelled note");
  fireEvent.click(within(form).getByRole("button", { name: "Cancel" }));
  await waitFor(() => expect(screen.queryByRole("form")).toBeNull());
  form = await openComment("filler 4");
  write(form, "fake escaped note");
  fireEvent.keyDown(field(form), { key: "Escape", code: "Escape" });
  await waitFor(() => expect(screen.queryByRole("form")).toBeNull());
  expect(cards()).toHaveLength(2);

  fireEvent.click(await selectLines(5, 7));
  form = await screen.findByRole("form");
  write(form, "fake range note");
  submit(form);
  await waitFor(() => expect(cards()).toHaveLength(3));

  key(focusLine(9), "c");
  form = await screen.findByRole("form");
  write(form, "fake key note");
  submit(form);
  await waitFor(() => expect(cards()).toHaveLength(4));

  expect(await copyReview(clipboard)).toBe(
    [
      "Review of src/alpha.txt:",
      "",
      "@src/alpha.txt#L1",
      "> alpha",
      "fake meta note",
      "",
      "@src/alpha.txt#L2",
      "> bravo",
      "fake line note",
      "",
      "@src/alpha.txt#L5-7",
      "> filler 5",
      "> filler 6",
      "> filler 7",
      "fake range note",
      "",
      "@src/alpha.txt#L9",
      "> filler 9",
      "fake key note",
    ].join("\n"),
  );

  expect(speechMarks(rowOf(2, "bravo")).length).toBeGreaterThan(0);
  expect(speechMarks(rowOf(6, "filler 6")).length).toBeGreaterThan(0);
  expect(speechMarks(rowOf(3, "filler 3"))).toHaveLength(0);

  fireEvent.click(within(cardWith("fake line note")).getByRole("button", { name: "Edit" }));
  form = await screen.findByRole("form");
  expect(field(form)).toHaveValue("fake line note");
  write(form, "fake edited note");
  submit(form);
  await waitFor(() => expect(cardWith("fake edited note")).toBeTruthy());
  expect(cards()).toHaveLength(4);
  expect(cards().some((c) => (c.textContent ?? "").includes("fake line note"))).toBe(false);

  fireEvent.click(within(cardWith("fake key note")).getByRole("button", { name: "Delete" }));
  await waitFor(() => expect(cards()).toHaveLength(3));
  expect(speechMarks(rowOf(9, "filler 9"))).toHaveLength(0);
  expect(await copyReview(clipboard)).not.toContain("#L9");
});

const REMOVED = "(removed lines, as in the last commit)";

test("comment_on_removed_lines", async () => {
  const file = repoFile();
  answerWith(file, MAIN);
  await mount(file);
  await addComment("charlie gone", "fake removed note");
  await addComment("bravo", "fake kept note");
  expect(await copyReview(clipboard)).toBe(
    [
      "Review of src/alpha.txt:",
      "",
      "@src/alpha.txt#L2",
      "> bravo",
      "fake kept note",
      "",
      `@src/alpha.txt#L3 ${REMOVED}`,
      "> charlie gone",
      "fake removed note",
    ].join("\n"),
  );
  cleanup();

  localStorage.setItem("peroun.viewer.diffLayout", "side");
  const side = repoFile();
  answerWith(side, MAIN);
  await mount(side, { mode: "diff" });
  expect(await screen.findByRole("figure", { name: "Diff, side by side" })).toBeInTheDocument();
  await addComment("old twelve", "fake old side note");
  await addComment("new fourteen", "fake new side note");
  const text = await copyReview(clipboard);
  expect(text).toContain(`@src/alpha.txt#L13 ${REMOVED}\n> old twelve\nfake old side note`);
  expect(text).toContain("@src/alpha.txt#L14\n> new fourteen\nfake new side note");
  expect(text.indexOf("#L13")).toBeLessThan(text.indexOf("#L14"));
});

test("comments_in_both_diffs", async () => {
  const file = repoFile();
  answerWith(file, MAIN);
  await mount(file, { mode: "diff" });
  fireEvent.click(await screen.findByRole("radio", { name: "Inline" }));
  expect(await screen.findByRole("figure", { name: "Diff" })).toBeInTheDocument();
  await addComment("new thirteen", "fake inline note");

  fireEvent.click(screen.getByRole("radio", { name: "Side by side" }));
  expect(await screen.findByRole("figure", { name: "Diff, side by side" })).toBeInTheDocument();
  await waitFor(() => expect(cards()).toHaveLength(1));
  expect(cardWith("fake inline note")).toBeTruthy();
  await addComment("charlie gone", "fake side note");

  fireEvent.click(screen.getByRole("radio", { name: "Inline" }));
  expect(await screen.findByRole("figure", { name: "Diff" })).toBeInTheDocument();
  await waitFor(() => expect(cards()).toHaveLength(2));
  expect(cardWith("fake side note")).toBeTruthy();
  expect(await copyReview(clipboard)).toBe(
    [
      "Review of src/alpha.txt:",
      "",
      `@src/alpha.txt#L3 ${REMOVED}`,
      "> charlie gone",
      "fake side note",
      "",
      "@src/alpha.txt#L13",
      "> new thirteen",
      "fake inline note",
    ].join("\n"),
  );
});

test("changed_lines_are_marked", async () => {
  const file = repoFile();
  vi.mocked(viewerApi.viewerText).mockResolvedValue(content(numbered(6)));
  vi.mocked(viewerApi.gitFileDiffFull).mockResolvedValue(diff(file, []));
  vi.mocked(api.gitFileDiff).mockResolvedValue(diff(file, []));
  const view = await mount(file);
  await addComment("line 2", "fake changed note");
  await addComment("line 5", "fake kept note");
  expect(screen.queryByText(/The lines changed/)).toBeNull();

  const edited = numbered(6).replace("line 2\n", "line 2 rewritten\n");
  vi.mocked(viewerApi.viewerText).mockResolvedValue(content(edited, { hash: "fake-hash-edited" }));
  view.rerender({ reloadKey: 1 });
  await textCell("line 2 rewritten");

  await waitFor(() =>
    expect(within(cardWith("fake changed note")).getByText(/The lines changed/)).toBeTruthy(),
  );
  expect(within(cardWith("fake kept note")).queryByText(/The lines changed/)).toBeNull();
  const text = await copyReview(clipboard);
  expect(text).toContain("@src/alpha.txt#L2\n> line 2\nfake changed note");
  expect(text).toContain("@src/alpha.txt#L5\n> line 5\nfake kept note");
});

test("review_controls_are_named", async () => {
  const file = repoFile();
  answerWith(file, MAIN);
  await mount(file);
  expect(
    await screen.findByRole("button", { name: "Accept change at lines 12 to 14" }),
  ).toBeInTheDocument();
  expect(screen.getByRole("button", { name: "Reject change at lines 12 to 14" })).toBeTruthy();

  const form = await openComment("bravo");
  expect(form).toHaveAccessibleName(/\b2\b/);
  expect(within(form).getByRole("textbox")).toHaveAccessibleName(/\S/);
  write(form, "fake named note");
  submit(form);
  await waitFor(() => expect(cards()).toHaveLength(1));

  fireEvent.click(await selectLines(5, 7));
  const range = await screen.findByRole("form");
  expect(range).toHaveAccessibleName(/\b5\b.*\b7\b/);
  write(range, "fake named range");
  submit(range);
  await waitFor(() => expect(cards()).toHaveLength(2));

  const one = cardWith("fake named note");
  expect(one).toHaveAccessibleName(/\b2\b/);
  expect(cardWith("fake named range")).toHaveAccessibleName(/\b5\b.*\b7\b/);
  for (const card of cards()) {
    const list = card.parentElement?.closest('[role="list"], ul, ol');
    expect(list, card.textContent ?? "").not.toBeNull();
  }
  expect(within(await bar()).getByRole("button", { name: /^Send to session/ })).toBeTruthy();
});
