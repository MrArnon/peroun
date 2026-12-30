import { cleanup, fireEvent, screen, waitFor } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import * as scm from "../../src/changes/scmApi";
import {
  CWD,
  changed,
  changes,
  choose,
  entry,
  findRow,
  isHeld,
  mount,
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

const listButton = (name: string) => screen.getByRole("button", { name });
const sentPaths = (fn: unknown) =>
  [...(vi.mocked(fn as (cwd: string, paths: string[]) => unknown).mock.lastCall?.[1] ?? [])].sort();

test("list_actions_send_every_shown_row", async () => {
  state.changes = changes([changed("beta.ts")]);
  state.status = status([
    entry("beta.ts", { unstaged: "modified" }),
    entry("gamma.ts", { untracked: true }),
    entry("notes.txt", { unstaged: "deleted" }),
    entry("delta.ts", { staged: "modified" }),
    entry("epsilon.ts", { staged: "added" }),
  ]);
  mount();

  await choose(UNSTAGED);
  await findRow("notes.txt");
  fireEvent.click(listButton("Stage all"));
  await waitFor(() => expect(scm.gitStage).toHaveBeenCalledTimes(1));
  expect(vi.mocked(scm.gitStage).mock.lastCall?.[0]).toBe(CWD);
  expect(sentPaths(scm.gitStage)).toEqual(["beta.ts", "gamma.ts", "notes.txt"]);
  await settle();

  fireEvent.click(listButton("Discard all"));
  await waitFor(() => expect(scm.gitDiscard).toHaveBeenCalledTimes(1));
  expect(vi.mocked(scm.gitDiscard).mock.lastCall?.[0]).toBe(CWD);
  expect(sentPaths(scm.gitDiscard)).toEqual(["beta.ts", "gamma.ts", "notes.txt"]);
  await settle();

  await choose(STAGED);
  await findRow("epsilon.ts");
  fireEvent.click(listButton("Unstage all"));
  await waitFor(() => expect(scm.gitUnstage).toHaveBeenCalledTimes(1));
  expect(vi.mocked(scm.gitUnstage).mock.lastCall?.[0]).toBe(CWD);
  expect(sentPaths(scm.gitUnstage)).toEqual(["delta.ts", "epsilon.ts"]);
});

test("list_actions_disable_without_rows", async () => {
  state.status = status([
    entry("beta.ts", { unstaged: "modified" }),
    entry("conflict.ts", { conflicted: true }),
  ]);
  mount();

  await choose(UNSTAGED);
  await findRow("beta.ts");
  const unstageAll = listButton("Unstage all");
  expect(unstageAll).toHaveAttribute("aria-disabled", "true");
  expect(unstageAll).not.toHaveAccessibleDescription("");
  expect(listButton("Stage all")).not.toHaveAttribute("aria-disabled", "true");
  expect(listButton("Discard all")).not.toHaveAttribute("aria-disabled", "true");
  fireEvent.click(unstageAll);
  await settle();
  expect(scm.gitUnstage).not.toHaveBeenCalled();

  fireEvent.click(listButton("Discard all"));
  await waitFor(() => expect(scm.gitDiscard).toHaveBeenCalledTimes(1));
  expect(sentPaths(scm.gitDiscard)).toEqual(["beta.ts"]);
  await settle();

  state.status = status([entry("conflict.ts", { conflicted: true })]);
  cleanup();
  mount("k-stage-2");
  await choose(UNSTAGED);
  await findRow("conflict.ts");
  const discardAll = listButton("Discard all");
  expect(discardAll).toHaveAttribute("aria-disabled", "true");
  expect(discardAll).not.toHaveAccessibleDescription("");
  fireEvent.click(discardAll);
  await settle();
  expect(scm.gitDiscard).toHaveBeenCalledTimes(1);

  state.status = status([entry("beta.ts", { unstaged: "modified" })]);
  cleanup();
  mount("k-stage-3");
  await choose(STAGED);
  await settle();
  vi.mocked(scm.gitStage).mockClear();
  vi.mocked(scm.gitDiscard).mockClear();
  for (const name of ["Stage all", "Unstage all", "Discard all"]) {
    const button = listButton(name);
    expect(isHeld(button)).toBe(true);
    expect(button).toHaveAttribute("aria-disabled", "true");
    expect(button).not.toBeDisabled();
    expect(button).not.toHaveAccessibleDescription("");
    fireEvent.click(button);
  }
  await settle();
  expect(scm.gitStage).not.toHaveBeenCalled();
  expect(scm.gitUnstage).not.toHaveBeenCalled();
  expect(scm.gitDiscard).not.toHaveBeenCalled();
});
