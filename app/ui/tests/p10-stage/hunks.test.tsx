import { cleanup, fireEvent, screen, waitFor } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import * as api from "../../src/api";
import * as scm from "../../src/changes/scmApi";
import * as editorApi from "../../src/editor/editorApi";
import {
  ALL,
  CWD,
  changed,
  changes,
  choose,
  entry,
  fileDiff,
  findRow,
  HEADERS,
  HUNK_IDS,
  mount,
  openDiff,
  resetMocks,
  STAGED,
  settle,
  state,
  status,
  UNSTAGED,
} from "./helpers";

vi.mock("../../src/api", async (importOriginal) => ({
  ...(await importOriginal<typeof import("../../src/api")>()),
  gitChanges: vi.fn(),
  gitFileDiff: vi.fn(),
  resolvePath: vi.fn(),
  openPath: vi.fn(),
  editorDirty: vi.fn(() => Promise.resolve()),
  editorExit: vi.fn(() => Promise.resolve()),
}));

vi.mock("../../src/editor/editorApi", async (importOriginal) => ({
  ...(await importOriginal<typeof import("../../src/editor/editorApi")>()),
  gitStatus: vi.fn(),
  gitFileDiffSide: vi.fn(),
}));

vi.mock("../../src/changes/scmApi", async (importOriginal) => ({
  ...(await importOriginal<typeof import("../../src/changes/scmApi")>()),
  gitStage: vi.fn(),
  gitUnstage: vi.fn(),
  gitDiscard: vi.fn(),
  gitStageHunk: vi.fn(),
  gitUnstageHunk: vi.fn(),
  gitDiscardHunk: vi.fn(),
}));

beforeEach(() => resetMocks());
afterEach(() => cleanup());

const HUNK_BUTTON = /hunk/i;
const hunkButtons = () => screen.queryAllByRole("button", { name: HUNK_BUTTON });
const NOTE = "Pick Not staged or Staged to act on parts of a file";

function plain() {
  state.changes = changes([changed("beta.ts")]);
  state.status = status([entry("beta.ts", { staged: "modified", unstaged: "modified" })]);
}

test("hunk_buttons_follow_the_side", async () => {
  plain();
  mount();

  await choose(UNSTAGED);
  await openDiff("beta.ts");
  await screen.findByText(HEADERS[1], { exact: false });
  for (const n of [1, 2]) {
    expect(screen.getByRole("button", { name: `Stage hunk ${n} of beta.ts` })).toBeInTheDocument();
    expect(
      screen.getByRole("button", { name: `Discard hunk ${n} of beta.ts` }),
    ).toBeInTheDocument();
  }
  expect(screen.queryAllByRole("button", { name: /^Unstage hunk/ })).toHaveLength(0);
  expect(hunkButtons()).toHaveLength(4);

  await choose(STAGED);
  await openDiff("beta.ts");
  await waitFor(() =>
    expect(screen.queryAllByRole("button", { name: /^Unstage hunk/ })).toHaveLength(2),
  );
  expect(screen.getByRole("button", { name: "Unstage hunk 1 of beta.ts" })).toBeInTheDocument();
  expect(screen.queryAllByRole("button", { name: /^(Stage|Discard) hunk/ })).toHaveLength(0);

  cleanup();
  await noHunkActionsForFilesWithout();
});

async function noHunkActionsForFilesWithout() {
  state.changes = changes([]);
  state.status = status([
    entry("gamma.ts", { untracked: true }),
    entry("image.png", { unstaged: "modified" }),
    entry("huge.json", { unstaged: "modified" }),
    entry("conflict.ts", { conflicted: true }),
  ]);
  vi.mocked(editorApi.gitFileDiffSide).mockImplementation((_cwd, path) =>
    Promise.resolve(
      fileDiff(path, {
        status: path === "gamma.ts" ? "added" : "modified",
        binary: path === "image.png",
        tooLarge: path === "huge.json",
      }),
    ),
  );
  vi.mocked(api.gitFileDiff).mockImplementation((_cwd, path) => Promise.resolve(fileDiff(path)));
  mount("k-stage-none");
  await choose(UNSTAGED);

  for (const path of ["gamma.ts", "image.png", "huge.json", "conflict.ts"]) {
    const row = await findRow(path);
    fireEvent.click(row.querySelector("button") as HTMLElement);
    await waitFor(() => {
      const calls = [
        ...vi.mocked(editorApi.gitFileDiffSide).mock.calls,
        ...vi.mocked(api.gitFileDiff).mock.calls,
      ];
      expect(calls.some((c) => c[1] === path)).toBe(true);
    });
    await settle();
    expect(hunkButtons()).toHaveLength(0);
    expect(row.querySelectorAll("button").length).toBeGreaterThan(1);
  }
}

test("all_shows_no_hunk_buttons", async () => {
  plain();
  mount();
  await choose(ALL);
  await openDiff("beta.ts");
  await screen.findByText(HEADERS[1], { exact: false });
  expect(hunkButtons()).toHaveLength(0);
  expect(screen.getByText(NOTE, { exact: false })).toBeInTheDocument();

  await choose(UNSTAGED);
  await openDiff("beta.ts");
  await waitFor(() => expect(hunkButtons().length).toBeGreaterThan(0));
  expect(screen.queryByText(NOTE, { exact: false })).toBeNull();
});

test("hunk_actions_send_index_and_id", async () => {
  plain();
  mount();

  await choose(UNSTAGED);
  await openDiff("beta.ts");
  fireEvent.click(await screen.findByRole("button", { name: "Stage hunk 2 of beta.ts" }));
  await waitFor(() =>
    expect(scm.gitStageHunk).toHaveBeenCalledWith(CWD, "beta.ts", 1, HUNK_IDS[1]),
  );
  await settle();

  fireEvent.click(await screen.findByRole("button", { name: "Discard hunk 1 of beta.ts" }));
  await waitFor(() =>
    expect(scm.gitDiscardHunk).toHaveBeenCalledWith(CWD, "beta.ts", 0, HUNK_IDS[0]),
  );
  await settle();

  await choose(STAGED);
  await openDiff("beta.ts");
  fireEvent.click(await screen.findByRole("button", { name: "Unstage hunk 2 of beta.ts" }));
  await waitFor(() =>
    expect(scm.gitUnstageHunk).toHaveBeenCalledWith(CWD, "beta.ts", 1, HUNK_IDS[1]),
  );

  for (const fn of [scm.gitStageHunk, scm.gitDiscardHunk, scm.gitUnstageHunk]) {
    for (const call of vi.mocked(fn).mock.calls) expect(call).toHaveLength(4);
  }
  expect(scm.gitStage).not.toHaveBeenCalled();
  expect(scm.gitDiscard).not.toHaveBeenCalled();
  expect(scm.gitUnstage).not.toHaveBeenCalled();
});
