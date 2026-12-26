import { cleanup, fireEvent, screen, waitFor, within } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import * as api from "../../../src/api";
import * as viewerApi from "../../../src/viewer/viewerApi";
import { mockVirtuoso } from "../../helpers/virtuoso";
import { add, ctx, del, diff, hunk, mount, REPO, removedRows, rowWith, textOf } from "./support";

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

const fullLines = [
  ctx("far away line", 1, 1),
  ctx("second far line", 2, 2),
  ctx("context near", 3, 3),
  del("the quick fox", 4),
  add("the slow fox", 4),
  ctx("context after", 5, 5),
];
const FULL = diff([hunk(fullLines, "@@ -1,5 +1,5 @@")]);
const SHORT = diff([hunk(fullLines.slice(2), "@@ -3,3 +3,3 @@")]);

const toDiff = async () => {
  fireEvent.click(await screen.findByRole("radio", { name: "Diff" }));
  await waitFor(() => expect(screen.getByRole("radio", { name: "Diff" })).toBeChecked());
};
const pick = (name: string) => fireEvent.click(screen.getByRole("radio", { name }));
const wholeFile = () => screen.getByRole("button", { name: "Whole file" });
const setWholeFile = (on: boolean) => {
  if ((wholeFile().getAttribute("aria-pressed") === "true") !== on) fireEvent.click(wholeFile());
};
const bodyText = () => document.body.textContent ?? "";
const count = (text: string) => screen.queryAllByText(text).length;

beforeEach(() => {
  localStorage.clear();
  vi.mocked(viewerApi.viewerStat).mockReset().mockResolvedValue(null);
  vi.mocked(viewerApi.viewerText)
    .mockReset()
    .mockResolvedValue({ text: textOf(fullLines), encoding: "utf-8", crlf: false });
  vi.mocked(viewerApi.gitFileDiffFull).mockReset().mockResolvedValue(FULL);
  vi.mocked(api.gitFileDiff).mockReset().mockResolvedValue(SHORT);
});

afterEach(cleanup);

test("inline_diff_uses_three_lines_of_context", async () => {
  await mount();
  await toDiff();
  pick("Inline");
  expect(screen.getByRole("radio", { name: "Inline" })).toBeChecked();
  expect(wholeFile()).toHaveAttribute("aria-pressed", "false");
  await waitFor(() => expect(api.gitFileDiff).toHaveBeenCalledWith(REPO.cwd, REPO.path));
  const figure = await screen.findByRole("figure", { name: "Diff" });
  await waitFor(() => expect(figure.textContent).toContain("the quick fox"));
  expect(figure.textContent).toMatch(/@@ -3,3 \+3,3 @@/);
  expect(figure.textContent).toContain("the slow fox");
  expect(figure.textContent).not.toContain("far away line");
  const lines = figure.querySelectorAll(".diff-ctx, .diff-del, .diff-add");
  expect(lines).toHaveLength(4);
});

test("whole_file_widens_the_context", async () => {
  await mount();
  await toDiff();
  pick("Inline");
  setWholeFile(true);
  expect(wholeFile()).toHaveAttribute("aria-pressed", "true");
  await waitFor(() =>
    expect(screen.getByRole("figure", { name: "Diff" }).textContent).toContain("far away line"),
  );
  expect(screen.getByRole("figure", { name: "Diff" }).textContent).toMatch(/@@ -1,5 \+1,5 @@/);

  pick("Side by side");
  setWholeFile(true);
  await waitFor(() => expect(count("far away line")).toBeGreaterThanOrEqual(2));
  expect(count("second far line")).toBeGreaterThanOrEqual(2);
  expect(bodyText()).toMatch(/@@ -1,5 \+1,5 @@/);
  expect(bodyText()).not.toMatch(/@@ -3,3 \+3,3 @@/);

  setWholeFile(false);
  await waitFor(() => expect(bodyText()).toMatch(/@@ -3,3 \+3,3 @@/));
  expect(count("far away line")).toBeLessThan(2);
  expect(count("context near")).toBeGreaterThanOrEqual(2);
});

test("diff_text_is_inert", async () => {
  const alert = vi.spyOn(window, "alert").mockImplementation(() => {});
  const hostile = [del("<img src=x onerror=alert(1)>\u202Eend", 1), add("safe replacement", 1)];
  vi.mocked(viewerApi.viewerText).mockResolvedValue({
    text: textOf(hostile),
    encoding: "utf-8",
    crlf: false,
  });
  vi.mocked(viewerApi.gitFileDiffFull).mockResolvedValue(diff([hunk(hostile, "@@ -1 +1 @@")]));
  vi.mocked(api.gitFileDiff).mockResolvedValue(diff([hunk(hostile, "@@ -1 +1 @@")]));
  const inert = (scope: HTMLElement) => {
    expect(document.querySelector("img")).toBeNull();
    expect(scope.textContent).toContain("<img src=x onerror=alert(1)>");
    expect(scope.textContent).toContain("<U+202E>");
    expect(scope.textContent).not.toContain("\u202E");
  };

  await mount();
  await waitFor(() => expect(removedRows()).toHaveLength(1));
  inert(rowWith("onerror", removedRows()) as HTMLElement);

  await toDiff();
  pick("Side by side");
  await waitFor(() => expect(bodyText()).toMatch(/@@ -1 \+1 @@/));
  inert(document.body);
  expect(within(document.body).queryAllByText(/<U\+202E>/).length).toBeGreaterThan(0);
  expect(alert).not.toHaveBeenCalled();
  alert.mockRestore();
});
