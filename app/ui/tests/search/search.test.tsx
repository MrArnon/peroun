import { act, cleanup, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import type { SearchFile, SearchHit, SearchQuery, SearchResults } from "../../src/api";
import { filesSearch } from "../../src/editor/editorApi";
import SearchPanel, { SEARCH_DELAY_MS } from "../../src/search/SearchPanel";

vi.mock("../../src/editor/editorApi", async (orig) => ({
  ...(await orig<typeof import("../../src/editor/editorApi")>()),
  filesSearch: vi.fn(),
}));

const FOLDER = "/fake/repo";
const INCLUDE = "Files to include";

const hit = (line: number, text: string, column = 0, length = 1, cut = 0): SearchHit => ({
  line,
  column,
  length,
  text,
  cut,
});
const group = (path: string, hits: SearchHit[]): SearchFile => ({ path, hits });
const results = (files: SearchFile[], over: Partial<SearchResults> = {}): SearchResults => ({
  files,
  matches: files.reduce((n, f) => n + f.hits.length, 0),
  capped: false,
  timedOut: false,
  error: null,
  ...over,
});
const query = (over: Partial<SearchQuery> = {}): SearchQuery => ({
  text: "alpha",
  matchCase: false,
  wholeWord: false,
  regex: false,
  include: null,
  ...over,
});

function deferred() {
  let resolve: (v: SearchResults) => void = () => {};
  const promise = new Promise<SearchResults>((r) => {
    resolve = r;
  });
  return { promise, resolve };
}

function mount() {
  const openFile = vi.fn();
  render(<SearchPanel folder={FOLDER} openFile={openFile} visible />);
  return { openFile };
}

function field(): HTMLElement {
  const boxes = [...screen.queryAllByRole("searchbox"), ...screen.queryAllByRole("textbox")];
  const found = boxes.find((b) => b !== screen.queryByRole("textbox", { name: INCLUDE }));
  if (!found) throw new Error("no search field");
  return found;
}

function type(el: HTMLElement, text: string) {
  fireEvent.change(el, { target: { value: text } });
}

async function wait(ms: number) {
  await act(async () => {
    await vi.advanceTimersByTimeAsync(ms);
  });
}

async function search(text: string, answer: SearchResults) {
  vi.mocked(filesSearch).mockResolvedValue(answer);
  const view = mount();
  type(field(), text);
  await wait(300);
  return view;
}

function items() {
  return [...screen.getByRole("tree").querySelectorAll<HTMLElement>('[role="treeitem"]')];
}

function visibleItems() {
  return screen.queryAllByRole("treeitem");
}

function press(key: string) {
  const el = document.activeElement;
  if (!el) throw new Error("nothing has focus");
  fireEvent.keyDown(el, { key });
}

function focusTree() {
  const tree = screen.getByRole("tree");
  const stop = tree.querySelector<HTMLElement>('[role="treeitem"][tabindex="0"]') ?? tree;
  act(() => stop.focus());
}

function summary(text: string | RegExp) {
  const line = screen.getByText(text);
  expect(line.closest('[role="status"]')).not.toBeNull();
  return line;
}

beforeEach(() => {
  vi.useFakeTimers();
  vi.mocked(filesSearch).mockReset();
});

afterEach(() => {
  cleanup();
  vi.useRealTimers();
});

test("searches_after_a_pause", async () => {
  expect(SEARCH_DELAY_MS).toBe(300);
  const running = deferred();
  vi.mocked(filesSearch).mockReturnValue(running.promise);
  mount();
  await wait(400);
  expect(filesSearch).not.toHaveBeenCalled();
  expect(screen.queryByRole("treeitem")).toBeNull();

  type(field(), "alp");
  await wait(100);
  type(field(), "alpha");
  await wait(299);
  expect(filesSearch).not.toHaveBeenCalled();
  await wait(1);
  expect(filesSearch).toHaveBeenCalledTimes(1);
  expect(filesSearch).toHaveBeenCalledWith(FOLDER, query());
  expect(screen.getByText("Searching…")).toBeInTheDocument();

  await act(async () => {
    running.resolve(results([group("src/alpha.ts", [hit(3, "const alpha = 1;", 6, 5)])]));
  });
  expect(screen.queryByText("Searching…")).toBeNull();
  expect(items()[0]).toHaveTextContent("src/alpha.ts");
  await wait(600);
  expect(filesSearch).toHaveBeenCalledTimes(1);
});

test("toggles_and_include_reach_the_query", async () => {
  await search("alpha", results([]));
  expect(filesSearch).toHaveBeenCalledTimes(1);
  const matchCase = screen.getByRole("button", { name: "Match case" });
  expect(matchCase).toHaveAttribute("aria-pressed", "false");
  expect(screen.getByRole("button", { name: "Whole word" })).toHaveAttribute(
    "aria-pressed",
    "false",
  );
  expect(screen.getByRole("button", { name: "Regular expression" })).toHaveAttribute(
    "aria-pressed",
    "false",
  );
  fireEvent.click(matchCase);
  expect(matchCase).toHaveAttribute("aria-pressed", "true");
  type(screen.getByRole("textbox", { name: INCLUDE }), "src/**");
  await wait(300);
  expect(filesSearch).toHaveBeenCalledTimes(2);
  expect(filesSearch).toHaveBeenLastCalledWith(
    FOLDER,
    query({ matchCase: true, include: "src/**" }),
  );
});

test("late_answers_are_dropped", async () => {
  const first = deferred();
  const second = deferred();
  vi.mocked(filesSearch).mockReturnValueOnce(first.promise).mockReturnValueOnce(second.promise);
  mount();
  type(field(), "alp");
  await wait(300);
  type(field(), "alpha");
  await wait(300);
  expect(filesSearch).toHaveBeenCalledTimes(2);
  await act(async () => {
    second.resolve(results([group("src/new.ts", [hit(1, "alpha")])]));
  });
  await act(async () => {
    first.resolve(results([group("src/old.ts", [hit(2, "alp")]), group("src/older.ts", [])]));
  });
  const all = items();
  expect(all).toHaveLength(2);
  expect(all[0]).toHaveTextContent("src/new.ts");
  expect(screen.queryByText(/old\.ts|older\.ts/)).toBeNull();
  expect(screen.queryByText("Searching…")).toBeNull();
});

test("results_group_by_file", async () => {
  await search(
    "alpha",
    results([
      group("src/alpha.ts", [hit(11, "one alpha", 4, 5), hit(30, "two alpha", 4, 5)]),
      group("docs/notes.md", [hit(40, "three alpha", 6, 5)]),
    ]),
  );
  const all = items();
  expect(all).toHaveLength(5);
  expect(all.map((el) => el.getAttribute("aria-expanded"))).toEqual([
    "true",
    null,
    null,
    "true",
    null,
  ]);
  expect(all[0]).toHaveTextContent("src/alpha.ts");
  expect(all[0].textContent).toMatch(/(?<!\d)2(?!\d)/);
  expect(all[1]).toHaveTextContent("11");
  expect(all[1]).toHaveTextContent("one alpha");
  expect(all[2]).toHaveTextContent("30");
  expect(all[2]).toHaveTextContent("two alpha");
  expect(all[3]).toHaveTextContent("docs/notes.md");
  expect(all[3].textContent).toMatch(/(?<!\d)1(?!\d)/);
  expect(all[4]).toHaveTextContent("40");
  expect(all[4]).toHaveTextContent("three alpha");
  summary(/3 matches in 2 files/);
});

test("marks_sit_on_the_match", async () => {
  await search(
    "FGHIJ",
    results([group("src/marks.ts", [hit(3, "abcdeFGHIJk\u202Em", 15, 5, 10)])]),
  );
  const row = items()[1];
  const marks = row.querySelectorAll("mark");
  expect(marks).toHaveLength(1);
  expect(marks[0].textContent).toBe("FGHIJ");
  expect(row).toHaveTextContent("abcdeFGHIJk<U+202E>m");
  expect(row.textContent).not.toContain("\u202E");
});

test("opens_at_line_and_column", async () => {
  const { openFile } = await search(
    "alpha",
    results([group("src/alpha.ts", [hit(7, "let alpha;", 4, 5)])]),
  );
  focusTree();
  if (document.activeElement !== items()[1]) press("ArrowDown");
  press("Enter");
  expect(openFile).toHaveBeenCalledTimes(1);
  expect(openFile).toHaveBeenCalledWith(`${FOLDER}/src/alpha.ts`, {
    edit: true,
    line: 7,
    column: 5,
  });

  openFile.mockClear();
  fireEvent.click(items()[1]);
  expect(openFile).toHaveBeenCalledTimes(1);
  expect(openFile).toHaveBeenCalledWith(`${FOLDER}/src/alpha.ts`, {
    edit: true,
    line: 7,
    column: 5,
  });
});

test("caps_and_time_notes", async () => {
  await search(
    "alpha",
    results([group("src/alpha.ts", [hit(1, "alpha", 0, 5)])], { capped: true, timedOut: true }),
  );
  expect(screen.getByText(/Showing the first 2,000 matches/)).toBeInTheDocument();
  expect(screen.getByText(/The search stopped after 10 s/)).toBeInTheDocument();
});

test("invalid_pattern_says_so", async () => {
  await search("(", results([], { error: "fatal: fake unmatched ( in pattern" }));
  expect(screen.getByText(/This pattern is not valid/)).toBeInTheDocument();
  expect(screen.getByText(/fatal: fake unmatched \( in pattern/)).toBeInTheDocument();
});

test("collapse_all", async () => {
  await search(
    "alpha",
    results([
      group("src/alpha.ts", [hit(1, "alpha one", 0, 5), hit(2, "alpha two", 0, 5)]),
      group("src/beta.ts", [hit(3, "alpha three", 0, 5)]),
    ]),
  );
  expect(visibleItems()).toHaveLength(5);
  fireEvent.click(screen.getByRole("button", { name: "Collapse all" }));
  const left = visibleItems();
  expect(left).toHaveLength(2);
  for (const el of left) expect(el).toHaveAttribute("aria-expanded", "false");
  expect(left[0]).toHaveTextContent("src/alpha.ts");
  expect(left[1]).toHaveTextContent("src/beta.ts");
});

test("result_text_is_inert", async () => {
  await search("x", results([group("src/inert.html", [hit(1, "<b>x</b>", 3, 1)])]));
  const row = items()[1];
  expect(row).toHaveTextContent("<b>x</b>");
  expect(row.querySelector("b")).toBeNull();
  expect(screen.getByRole("tree").querySelector("b")).toBeNull();
});
