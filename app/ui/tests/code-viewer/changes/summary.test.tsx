import { cleanup, fireEvent, screen, waitFor } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import * as api from "../../../src/api";
import * as viewerApi from "../../../src/viewer/viewerApi";
import { mockVirtuoso } from "../../helpers/virtuoso";
import { add, ctx, del, diff, file, hunk, mount, REPO, tinted } from "./support";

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

const PLAIN = "plain one\nplain two\n";
const summaryText = () => document.body.textContent ?? "";

beforeEach(() => {
  localStorage.clear();
  vi.mocked(api.gitFileDiff).mockReset();
  vi.mocked(viewerApi.viewerStat).mockReset().mockResolvedValue(null);
  vi.mocked(viewerApi.viewerText)
    .mockReset()
    .mockResolvedValue({ text: PLAIN, encoding: "utf-8", crlf: false });
  vi.mocked(viewerApi.gitFileDiffFull).mockReset().mockResolvedValue(diff([]));
});

afterEach(cleanup);

test("summary_line_counts", async () => {
  const lines = [
    ...[1, 2, 3, 4].map((n) => del(`old row ${n}`, n)),
    ...Array.from({ length: 12 }, (_, i) => add(`new row ${i + 1}`, i + 1)),
    ctx("tail one", 5, 13),
    ctx("tail two", 6, 14),
  ];
  vi.mocked(viewerApi.viewerText).mockResolvedValue({
    text: `${lines
      .filter((l) => l.newNo !== null)
      .map((l) => l.text)
      .join("\n")}\n`,
    encoding: "utf-8",
    crlf: false,
  });
  vi.mocked(viewerApi.gitFileDiffFull).mockResolvedValue(diff([hunk(lines)]));
  await mount();
  await waitFor(() =>
    expect(summaryText()).toMatch(/Changes against the last commit:\s*\+12\s*−4/),
  );
  expect(screen.getByRole("radio", { name: "File" })).toBeChecked();
  fireEvent.click(screen.getByRole("button", { name: "Show diff" }));
  await waitFor(() => expect(screen.getByRole("radio", { name: "Diff" })).toBeChecked());
  cleanup();

  vi.mocked(viewerApi.gitFileDiffFull).mockResolvedValue(diff([]));
  await mount();
  expect(await screen.findByText(/No changes against the last commit/)).toBeInTheDocument();
});

test("not_shown_reasons", async () => {
  const withChange = [hunk([ctx("plain one", 1, 1), add("plain two", 2)])];
  const full = vi.mocked(viewerApi.gitFileDiffFull);
  const cases: [() => void, RegExp][] = [
    [() => full.mockResolvedValue(diff([], { binary: true })), /Binary file/],
    [() => full.mockResolvedValue(diff(withChange, { tooLarge: true })), /Too large to compare/],
    [() => full.mockRejectedValue("This file is ignored by git"), /Ignored by git/],
    [() => full.mockRejectedValue("Git took too long"), /Git took too long/],
  ];
  for (const [answer, reason] of cases) {
    answer();
    await mount();
    expect(await screen.findByText(reason)).toBeInTheDocument();
    expect(await screen.findByText("plain one")).toBeInTheDocument();
    expect(screen.getByText("plain two")).toBeInTheDocument();
    expect(tinted()).toHaveLength(0);
    expect(summaryText()).not.toMatch(/Changes against the last commit:/);
    cleanup();
  }
});

test("outside_a_repository_asks_nothing", async () => {
  await mount({ file: file({ repo: null }) });
  expect(await screen.findByText(/Not in a git repository/)).toBeInTheDocument();
  expect(await screen.findByText("plain one")).toBeInTheDocument();
  expect(viewerApi.gitFileDiffFull).not.toHaveBeenCalled();
  expect(api.gitFileDiff).not.toHaveBeenCalled();
  expect(tinted()).toHaveLength(0);
});

test("refresh_on_reload", async () => {
  const view = await mount();
  await waitFor(() => expect(viewerApi.gitFileDiffFull).toHaveBeenCalledTimes(1));
  expect(viewerApi.gitFileDiffFull).toHaveBeenCalledWith(REPO.cwd, REPO.path);
  view.rerender({ reloadKey: 1 });
  await waitFor(() => expect(viewerApi.gitFileDiffFull).toHaveBeenCalledTimes(2));
  expect(viewerApi.gitFileDiffFull).toHaveBeenLastCalledWith(REPO.cwd, REPO.path);
});
