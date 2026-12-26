// @ts-expect-error the UI's types leave out Node.js
import { readFileSync } from "node:fs";
// @ts-expect-error the UI's types leave out Node.js
import { fileURLToPath } from "node:url";
import { act, cleanup, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import type { SearchResults } from "../../src/api";
import { filesSearch } from "../../src/editor/editorApi";
import SearchPanel from "../../src/search/SearchPanel";

vi.mock("../../src/editor/editorApi", async (orig) => ({
  ...(await orig<typeof import("../../src/editor/editorApi")>()),
  filesSearch: vi.fn(),
}));

const FOLDER = "/fake/repo";

async function search(text: string) {
  render(<SearchPanel folder={FOLDER} openFile={vi.fn()} visible />);
  fireEvent.change(screen.getByRole("searchbox", { name: "Search" }), { target: { value: text } });
  await act(async () => {
    await vi.advanceTimersByTimeAsync(300);
  });
}

beforeEach(() => {
  vi.useFakeTimers();
  vi.mocked(filesSearch).mockReset();
});

afterEach(() => {
  cleanup();
  vi.useRealTimers();
});

test("a_failed_search_is_not_an_invalid_pattern", async () => {
  vi.mocked(filesSearch).mockRejectedValue("Fake folder refused");
  await search("alpha");
  const status = screen.getByText("Search failed").closest('[role="status"]');
  expect(status).not.toBeNull();
  expect(status).toHaveTextContent("Fake folder refused");
  expect(screen.queryByText(/This pattern is not valid/)).toBeNull();
});

test("tree_items_name_their_parts", async () => {
  const answer: SearchResults = {
    files: [{ path: "src/a.ts", hits: [{ line: 7, column: 0, length: 5, text: "alpha", cut: 0 }] }],
    matches: 1,
    capped: false,
    timedOut: false,
    error: null,
  };
  vi.mocked(filesSearch).mockResolvedValue(answer);
  await search("alpha");
  const [group, row] = screen.getAllByRole("treeitem");
  expect(group).toHaveAccessibleName(/src\/a\.ts\s*,\s*1\s*match$/);
  expect(row).toHaveAccessibleName(/^Line\s*7\s*:\s*alpha$/);
});

test("the_match_mark_is_not_colour_alone", () => {
  const url = import.meta.url.replace(
    /tests\/search\/answers\.test\.tsx$/,
    "src/search/search.css",
  );
  const css: string = readFileSync(fileURLToPath(url), "utf8");
  const rule = css.match(/\.search-text mark \{([^}]*)\}/)?.[1] ?? "";
  expect(rule).toContain("color: var(--warn-fg)");
  expect(rule).toMatch(/font-weight: 700|text-decoration: underline/);
});
