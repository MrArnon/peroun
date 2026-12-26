import { cleanup, fireEvent, screen, waitFor, within } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { buildModel } from "../../../src/viewer/code/changes/model";
import * as viewerApi from "../../../src/viewer/viewerApi";
import { mockVirtuoso } from "../../helpers/virtuoso";
import {
  addedRows,
  ctx,
  diff,
  hunk,
  del as minus,
  mixed,
  mount,
  add as plus,
  precedes,
  removedRows,
  rowWith,
  textOf,
} from "./support";

vi.mock("../../../src/api", async (importOriginal) => ({
  ...(await importOriginal<typeof import("../../../src/api")>()),
  gitFileDiff: vi.fn(),
}));
vi.mock("../../../src/viewer/viewerApi", async (importOriginal) => ({
  ...(await importOriginal<typeof import("../../../src/viewer/viewerApi")>()),
  viewerText: vi.fn(),
  viewerStat: vi.fn(),
  gitFileDiffFull: vi.fn(),
}));
vi.mock("../../../src/viewer/tokens/tokenize", async (importOriginal) => ({
  ...(await importOriginal<typeof import("../../../src/viewer/tokens/tokenize")>()),
  tokenize: vi.fn((text: string) =>
    Promise.resolve(text.split("\n").map((t) => [{ text: t, type: null }])),
  ),
}));

mockVirtuoso();

const answerWith = (lines: Parameters<typeof hunk>[0]) => {
  vi.mocked(viewerApi.viewerText).mockResolvedValue({
    text: textOf(lines),
    encoding: "utf-8",
    crlf: false,
  });
  vi.mocked(viewerApi.gitFileDiffFull).mockResolvedValue(diff([hunk(lines)]));
};

const triangles = () => [...document.querySelectorAll('[class*="triangle"]')];
const bar = (row: Element) => row.querySelector('[class*="bar"]');
// After the changed row and before foxtrot: where "echo gone" was removed.
const atTheDeletion = (t: Element) => {
  const changed = rowWith("charlie two", addedRows());
  return !changed.contains(t) && precedes(changed, t) && precedes(t, screen.getByText("foxtrot"));
};

beforeEach(() => {
  localStorage.clear();
  vi.mocked(viewerApi.viewerText).mockReset();
  vi.mocked(viewerApi.viewerStat).mockReset().mockResolvedValue(null);
  vi.mocked(viewerApi.gitFileDiffFull).mockReset();
  answerWith(mixed);
});

afterEach(cleanup);

test("removed_rows_sit_above_the_next_line", async () => {
  const model = buildModel(diff([hunk(mixed)]), 6);
  expect(model.removedAt.get(3)?.map((r) => r.text)).toEqual(["charlie one"]);
  expect(model.removedAt.get(5)?.map((r) => r.text)).toEqual(["echo gone"]);
  expect(model.removedAt.get(5)?.[0].oldNo).toBe(5);
  expect(model.removedAt.get(6)?.map((r) => r.text)).toEqual(["golf tail"]);
  expect([...model.removedAt.keys()].sort((a, b) => a - b)).toEqual([3, 5, 6]);

  await mount();
  await waitFor(() => expect(removedRows()).toHaveLength(3));
  const charlieOld = rowWith("charlie one", removedRows());
  expect(precedes(screen.getByText("bravo"), charlieOld)).toBe(true);
  expect(precedes(charlieOld, rowWith("charlie two", addedRows()))).toBe(true);
  const echo = rowWith("echo gone", removedRows());
  expect(precedes(screen.getByText("delta"), echo)).toBe(true);
  expect(precedes(echo, screen.getByText("foxtrot"))).toBe(true);
  expect(echo.textContent).toContain("5");
  expect(precedes(screen.getByText("foxtrot"), rowWith("golf tail", removedRows()))).toBe(true);
});

test("changed_lines_get_word_marks", async () => {
  const lines = [ctx("keep", 1, 1), minus("let a = 1", 2), plus("let a = 2", 2)];
  const model = buildModel(diff([hunk(lines)]), 2);
  expect(model.kinds).toEqual([null, "changed"]);
  expect(model.parts.get(1)?.length ?? 0).toBeGreaterThan(0);

  answerWith(lines);
  await mount();
  await waitFor(() => expect(removedRows()).toHaveLength(1));
  const marks = (row: Element, change: string) =>
    [...row.querySelectorAll(`mark[data-change="${change}"]`)].map((m) => m.textContent);
  expect(marks(rowWith("let a = 2", addedRows()), "add")).toContain("2");
  expect(marks(rowWith("let a = 1", removedRows()), "del")).toContain("1");
});

test("gutter_shapes_per_kind", async () => {
  await mount();
  await waitFor(() => expect(addedRows()).toHaveLength(2));
  const added = bar(rowWith("inserted fresh row", addedRows()));
  const changed = bar(rowWith("charlie two", addedRows()));
  expect(added).not.toBeNull();
  expect(changed).not.toBeNull();
  expect(added?.className).not.toBe(changed?.className);
  expect(added?.className).not.toMatch(/triangle/);
  expect(changed?.className).not.toMatch(/triangle/);
  await waitFor(() => expect(triangles().length).toBeGreaterThan(0));
  for (const t of triangles()) expect(t.className).not.toMatch(/bar/);
  expect(triangles().some(atTheDeletion)).toBe(true);
});

test("hide_removed_lines", async () => {
  await mount();
  await waitFor(() => expect(removedRows()).toHaveLength(3));
  const toggle = screen.getByRole("button", { name: "Hide removed lines" });
  expect(toggle).toHaveAttribute("aria-pressed", "false");
  fireEvent.click(toggle);
  expect(toggle).toHaveAttribute("aria-pressed", "true");
  await waitFor(() => expect(removedRows()).toHaveLength(0));
  expect(addedRows()).toHaveLength(2);
  expect(triangles().some(atTheDeletion)).toBe(true);
  fireEvent.click(toggle);
  await waitFor(() => expect(removedRows()).toHaveLength(3));
});

test("hidden_text_names_each_kind", async () => {
  await mount();
  await waitFor(() => expect(removedRows()).toHaveLength(3));
  const cases: [string, string, () => Element[]][] = [
    ["inserted fresh row", "added", addedRows],
    ["charlie two", "changed", addedRows],
    ["echo gone", "removed", removedRows],
  ];
  for (const [text, word, rows] of cases) {
    const row = rowWith(text, rows());
    const hidden = within(row as HTMLElement).getByText(word);
    expect(hidden.closest('[aria-hidden="true"]')).toBeNull();
  }
});
