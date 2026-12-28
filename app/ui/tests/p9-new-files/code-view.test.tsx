import { cleanup, render, screen, waitFor } from "@testing-library/react";
import type { ComponentType } from "react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import * as api from "../../src/api";
import * as viewerApi from "../../src/viewer/viewerApi";
import { add, ctx, diff, hunk, mount, REPO, tinted } from "../code-viewer/changes/support";
import { mockVirtuoso } from "../helpers/virtuoso";

vi.mock("../../src/api", async (importOriginal) => ({
  ...(await importOriginal<typeof import("../../src/api")>()),
  gitFileDiff: vi.fn(),
}));
vi.mock("../../src/viewer/viewerApi", async (importOriginal) => ({
  ...(await importOriginal<typeof import("../../src/viewer/viewerApi")>()),
  viewerText: vi.fn(),
  viewerStat: vi.fn(),
  gitFileDiffFull: vi.fn(),
}));
vi.mock("../../src/viewer/tokens/tokenize", async (importOriginal) => ({
  ...(await importOriginal<typeof import("../../src/viewer/tokens/tokenize")>()),
  tokenize: vi.fn((text: string) =>
    Promise.resolve(text.split("\n").map((t) => [{ text: t, type: null }])),
  ),
}));

mockVirtuoso();

const TEXT = "fake new one\nfake new two\nfake new three\n";
const NEW = diff(
  [hunk([add("fake new one", 1), add("fake new two", 2), add("fake new three", 3)])],
  { status: "untracked" },
);
const NOT_COMMITTED = /Not committed yet/;
const NO_CHANGES = /No changes against the last commit/;
const COUNTED = /Changes against the last commit:/;
const bodyText = () => document.body.textContent ?? "";
const OTHER_BARS = /toolbar|scrollbar|sidebar|tabbar|navbar|statusbar/i;
const lineMarks = () => [
  ...tinted(),
  ...[...document.querySelectorAll('[class*="bar"], [class*="triangle"]')].filter(
    (el) => !OTHER_BARS.test(el.getAttribute("class") ?? ""),
  ),
];

beforeEach(() => {
  localStorage.clear();
  vi.mocked(api.gitFileDiff).mockReset().mockResolvedValue(NEW);
  vi.mocked(viewerApi.viewerStat).mockReset().mockResolvedValue(null);
  vi.mocked(viewerApi.viewerText)
    .mockReset()
    .mockResolvedValue({ text: TEXT, encoding: "utf-8", crlf: false });
  vi.mocked(viewerApi.gitFileDiffFull).mockReset().mockResolvedValue(NEW);
});

afterEach(cleanup);

async function cleanMarks(): Promise<number> {
  vi.mocked(viewerApi.gitFileDiffFull).mockResolvedValueOnce(diff([]));
  await mount();
  await screen.findByText(NO_CHANGES);
  expect(await screen.findByText("fake new two")).toBeInTheDocument();
  const count = lineMarks().length;
  cleanup();
  return count;
}

type SummaryProps = {
  reason: string | null;
  counts: { added: number; removed: number } | null;
  accepted?: [number, number];
  onShowDiff: (() => void) | null;
  untracked?: boolean;
};

async function summaryLine(): Promise<ComponentType<SummaryProps>> {
  const mod = (await import("../../src/viewer/code/changes/SummaryLine")) as unknown as Record<
    string,
    unknown
  >;
  const found = mod.SummaryLine ?? mod.default;
  if (!found) throw new Error("SummaryLine has no component export");
  return found as ComponentType<SummaryProps>;
}

test("new_files_show_as_themselves", async () => {
  const clean = await cleanMarks();

  await mount();
  expect(await screen.findByText(NOT_COMMITTED)).toBeInTheDocument();
  await waitFor(() => expect(viewerApi.gitFileDiffFull).toHaveBeenCalledWith(REPO.cwd, REPO.path));
  for (const line of ["fake new one", "fake new two", "fake new three"]) {
    expect(screen.getByText(line)).toBeInTheDocument();
  }
  expect(tinted()).toHaveLength(0);
  expect(lineMarks()).toHaveLength(clean);
  expect(screen.queryByRole("button", { name: "Show diff" })).toBeNull();
  expect(bodyText()).not.toMatch(NO_CHANGES);
  expect(bodyText()).not.toMatch(COUNTED);
  cleanup();

  const Summary = await summaryLine();
  const onShowDiff = vi.fn();
  render(
    <Summary reason={null} counts={{ added: 3, removed: 0 }} onShowDiff={onShowDiff} untracked />,
  );
  expect(screen.getByText(NOT_COMMITTED)).toBeInTheDocument();
  expect(screen.queryByRole("button", { name: "Show diff" })).toBeNull();
  expect(bodyText()).not.toMatch(COUNTED);
  expect(onShowDiff).not.toHaveBeenCalled();
});

test("tracked_files_without_changes_keep_the_line", async () => {
  vi.mocked(viewerApi.gitFileDiffFull).mockResolvedValue(diff([]));
  await mount();
  expect(await screen.findByText(NO_CHANGES)).toBeInTheDocument();
  expect(bodyText()).not.toMatch(NOT_COMMITTED);
  expect(tinted()).toHaveLength(0);
  cleanup();

  const changed = [ctx("fake new one", 1, 1), add("fake new two", 2), ctx("fake new three", 2, 3)];
  vi.mocked(viewerApi.gitFileDiffFull).mockResolvedValue(diff([hunk(changed)]));
  await mount();
  await waitFor(() => expect(bodyText()).toMatch(/Changes against the last commit:\s*\+1/));
  expect(screen.getByRole("button", { name: "Show diff" })).toBeInTheDocument();
  expect(tinted().length).toBeGreaterThan(0);
  expect(bodyText()).not.toMatch(NOT_COMMITTED);
});
