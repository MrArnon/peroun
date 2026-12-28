import { cleanup, fireEvent, screen, waitFor } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import * as viewerApi from "../../src/viewer/viewerApi";
import { mockVirtuoso } from "../helpers/virtuoso";
import {
  acceptButtons,
  addedRows,
  answerFixture,
  bodyText,
  changeButtons,
  diff,
  flush,
  isAccepted,
  mount,
  removedRows,
  repoFile,
  resetMocks,
  rowWith,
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

beforeEach(() => {
  resetMocks();
  virtuoso.setRange(0, 999);
});

afterEach(cleanup);

// The three runs of the fixture's whole-file hunk, by a row each shows.
const runRows = () => [
  rowWith("third changed", addedRows()),
  rowWith("tenth changed", addedRows()),
  rowWith("line 17", removedRows()),
];
const marks = () => runRows().map(isAccepted);
const hiddenAccepted = () =>
  screen.queryAllByText("accepted").filter((el) => el.closest('[aria-hidden="true"]') === null);

test("accept_marks_and_counts", async () => {
  const file = repoFile("three.txt", "three.txt");
  answerFixture(file, "three");
  await mount(file);
  const accepts = await changeButtons("Accept", 3);
  expect(marks()).toEqual([false, false, false]);
  expect(hiddenAccepted()).toHaveLength(0);

  fireEvent.click(accepts[1]);
  await waitFor(() => expect(bodyText()).toMatch(/1 of 3 accepted/));
  expect(bodyText()).toMatch(/\+2\s*−3/);
  expect(marks()).toEqual([false, true, false]);
  expect(isAccepted(rowWith("line 10", removedRows()))).toBe(true);
  expect(hiddenAccepted().length).toBeGreaterThan(0);
  const run = [rowWith("line 10", removedRows()), rowWith("tenth changed", addedRows())];
  for (const el of hiddenAccepted()) {
    expect(run.some((row) => row.contains(el) || isAccepted(el))).toBe(true);
  }

  const undo = await screen.findByRole("button", { name: /^Undo accept/ });
  fireEvent.click(undo);
  await waitFor(() => expect(marks()).toEqual([false, false, false]));
  expect(bodyText()).not.toMatch(/1 of 3 accepted/);
  expect(acceptButtons()).toHaveLength(3);
});

test("accept_all", async () => {
  const file = repoFile("three.txt", "three.txt");
  answerFixture(file, "three");
  await mount(file);
  await changeButtons("Accept", 3);
  fireEvent.click(screen.getByRole("button", { name: "Accept all" }));
  await waitFor(() => expect(bodyText()).toMatch(/3 of 3 accepted/));
  expect(marks()).toEqual([true, true, true]);
});

test("accepts_follow_fingerprints", async () => {
  const file = repoFile("three.txt", "three.txt");
  const loaded = answerFixture(file, "three");
  const view = await mount(file);
  await changeButtons("Accept", 3);
  fireEvent.click(screen.getByRole("button", { name: "Accept all" }));
  await waitFor(() => expect(bodyText()).toMatch(/3 of 3 accepted/));

  view.rerender({ reloadKey: 1 });
  await waitFor(() => expect(viewerApi.gitFileDiffFull).toHaveBeenCalledTimes(2));
  await flush();
  expect(bodyText()).toMatch(/3 of 3 accepted/);
  expect(marks()).toEqual([true, true, true]);

  const rewritten = structuredClone(loaded.hunks);
  rewritten[0].changes[1].fingerprint = "fake-fingerprint-rewritten-by-the-agent";
  vi.mocked(viewerApi.gitFileDiffFull).mockResolvedValue(diff(file, rewritten));
  view.rerender({ reloadKey: 2 });
  await waitFor(() => expect(bodyText()).toMatch(/2 of 3 accepted/));
  expect(marks()).toEqual([true, false, true]);
});
