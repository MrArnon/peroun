import { act, cleanup, fireEvent, screen, waitFor, within } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import * as scm from "../../src/changes/scmApi";
import { setDirty } from "../../src/editor/dirty";
import * as editorApi from "../../src/editor/editorApi";
import { onRepoChanged } from "../../src/workspace/repoSignal";
import {
  CANCELLED,
  CWD,
  choose,
  DONE,
  deferred,
  entry,
  findRow,
  type GitStep,
  isHeld,
  mount,
  openDiff,
  radio,
  resetMocks,
  STAGED,
  settle,
  showButton,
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

let signals: string[] = [];
let stopListening: () => void = () => {};

beforeEach(() => {
  signals = [];
  stopListening = onRepoChanged(CWD, () => signals.push(CWD));
  state.status = status([
    entry("beta.ts", { unstaged: "modified" }),
    entry("gamma.ts", { unstaged: "modified" }),
  ]);
});

afterEach(() => {
  stopListening();
  cleanup();
  for (const p of ["beta.ts", "gamma.ts"]) setDirty(`${CWD}/${p}`, false);
});

const statusCalls = () => vi.mocked(editorApi.gitStatus).mock.calls.length;
const button = (row: HTMLElement, name: string) => within(row).getByRole("button", { name });
const FAILED: GitStep = {
  kind: "failed",
  code: "other",
  reason: "Git could not stage beta.ts (fake reason)",
  hook: null,
  output: "fatal: fake output line one\nfake output line two",
};

test("a_running_step_holds_the_other_actions", async () => {
  const step = deferred<GitStep>();
  vi.mocked(scm.gitStage).mockImplementationOnce(() => step.promise);
  mount();
  await choose(UNSTAGED);

  const stage = button(await findRow("beta.ts"), "Stage beta.ts");
  fireEvent.click(stage);
  await waitFor(() => expect(scm.gitStage).toHaveBeenCalledTimes(1));
  await settle();
  const running = button(await findRow("beta.ts"), "Stage beta.ts");
  expect(
    running.getAttribute("aria-busy") === "true" ||
      running.querySelector('[role="progressbar"], [class*="spin"]') !== null,
  ).toBe(true);

  fireEvent.click(button(await findRow("gamma.ts"), "Stage gamma.ts"));
  fireEvent.click(button(await findRow("gamma.ts"), "Discard gamma.ts"));
  fireEvent.click(screen.getByRole("button", { name: "Discard all" }));
  fireEvent.keyDown(within(await findRow("gamma.ts")).getAllByRole("button")[0], { key: "s" });
  await settle();
  expect(scm.gitStage).toHaveBeenCalledTimes(1);
  expect(scm.gitDiscard).not.toHaveBeenCalled();
  expect(isHeld(screen.getByRole("button", { name: "Discard all" }))).toBe(true);

  await act(async () => step.resolve(DONE));
  await settle();
  await waitFor(() =>
    expect(
      isHeld(button(showButton("gamma.ts")?.closest("li") as HTMLElement, "Stage gamma.ts")),
    ).toBe(false),
  );
  fireEvent.click(button(await findRow("gamma.ts"), "Stage gamma.ts"));
  await waitFor(() =>
    expect(vi.mocked(scm.gitStage).mock.calls).toContainEqual([CWD, ["gamma.ts"]]),
  );
});

test("cancelled_steps_change_nothing", async () => {
  vi.mocked(scm.gitStage).mockResolvedValue(CANCELLED);
  vi.mocked(scm.gitDiscard).mockResolvedValue(CANCELLED);
  vi.mocked(scm.gitStageHunk).mockResolvedValue(CANCELLED);
  mount();
  await choose(UNSTAGED);
  await findRow("beta.ts");
  await settle();
  const before = statusCalls();

  fireEvent.click(button(await findRow("beta.ts"), "Stage beta.ts"));
  await waitFor(() => expect(scm.gitStage).toHaveBeenCalledTimes(1));
  await settle();
  fireEvent.click(button(await findRow("gamma.ts"), "Discard gamma.ts"));
  await waitFor(() => expect(scm.gitDiscard).toHaveBeenCalledTimes(1));
  await settle();

  expect(statusCalls()).toBe(before);
  expect(signals).toEqual([]);
  expect(screen.queryByRole("alert")).toBeNull();
  expect(document.body.textContent).not.toMatch(/cancel/i);
  expect(button(await findRow("beta.ts"), "Stage beta.ts")).not.toHaveAttribute(
    "aria-disabled",
    "true",
  );

  await openDiff("beta.ts");
  await settle();
  const beforeHunk = statusCalls();
  fireEvent.click(await screen.findByRole("button", { name: "Stage hunk 1 of beta.ts" }));
  await waitFor(() => expect(scm.gitStageHunk).toHaveBeenCalledTimes(1));
  await settle();
  expect(statusCalls()).toBe(beforeHunk);
  expect(signals).toEqual([]);
  expect(screen.queryByRole("alert")).toBeNull();
});

test("done_refreshes_and_signals_the_repository", async () => {
  mount();
  await choose(UNSTAGED);
  await findRow("beta.ts");
  await waitFor(() => expect(radio(STAGED)).toHaveAccessibleName(/^Staged( 0)?$/));
  expect(radio(UNSTAGED)).toHaveAccessibleName("Not staged 2");
  await settle();
  const before = statusCalls();

  vi.mocked(scm.gitStage).mockImplementationOnce(async () => {
    state.status = status([
      entry("beta.ts", { staged: "modified" }),
      entry("gamma.ts", { unstaged: "modified" }),
    ]);
    return DONE;
  });
  fireEvent.click(button(await findRow("beta.ts"), "Stage beta.ts"));
  await waitFor(() => expect(statusCalls()).toBeGreaterThan(before));
  expect(vi.mocked(editorApi.gitStatus).mock.lastCall).toEqual([CWD]);
  await waitFor(() => expect(signals.length).toBeGreaterThan(0));
  await waitFor(() => expect(radio(STAGED)).toHaveAccessibleName("Staged 1"));
  expect(radio(UNSTAGED)).toHaveAccessibleName("Not staged 1");
  await waitFor(() => expect(showButton("beta.ts")).toBeUndefined());
  expect(screen.queryByRole("alert")).toBeNull();

  signals = [];
  await openDiff("gamma.ts");
  await settle();
  const beforeHunk = statusCalls();
  fireEvent.click(await screen.findByRole("button", { name: "Stage hunk 1 of gamma.ts" }));
  await waitFor(() => expect(statusCalls()).toBeGreaterThan(beforeHunk));
  await waitFor(() => expect(signals.length).toBeGreaterThan(0));
});

test("errors_show_as_an_alert_with_the_output", async () => {
  vi.mocked(scm.gitStage).mockResolvedValue(FAILED);
  mount();
  await choose(UNSTAGED);
  fireEvent.click(button(await findRow("beta.ts"), "Stage beta.ts"));

  const alert = await screen.findByRole("alert");
  expect(alert).toHaveTextContent(FAILED.kind === "failed" ? FAILED.reason : "");
  expect(
    screen.getAllByRole("alert").filter((a) => (a.textContent ?? "").includes("fake reason")),
  ).toHaveLength(1);
  expect(screen.queryByText(/fake output line one/)).toBeNull();

  fireEvent.click(screen.getByRole("button", { name: "Show output" }));
  const line = await screen.findByText(/fake output line one/);
  const region = line.closest('[role="region"], section[aria-label], section[aria-labelledby]');
  expect(region).not.toBeNull();
  expect(region?.textContent).toContain("fake output line two");
  expect(alert.contains(region)).toBe(false);
  expect(
    alert.compareDocumentPosition(region as Node) & Node.DOCUMENT_POSITION_FOLLOWING,
  ).toBeTruthy();
  const list = (await findRow("gamma.ts")).closest("ul, ol") as HTMLElement;
  expect(alert.compareDocumentPosition(list) & Node.DOCUMENT_POSITION_FOLLOWING).toBeTruthy();
  expect(signals).toEqual([]);
});

test("unsaved_files_are_not_discarded", async () => {
  const unsaved = "beta.ts has unsaved changes; save or discard them first";
  act(() => setDirty(`${CWD}/beta.ts`, true));
  mount();
  await choose(UNSTAGED);

  fireEvent.click(button(await findRow("beta.ts"), "Discard beta.ts"));
  expect(await screen.findByText(unsaved, { exact: false })).toBeInTheDocument();
  await settle();
  expect(scm.gitDiscard).not.toHaveBeenCalled();

  fireEvent.keyDown(within(await findRow("beta.ts")).getAllByRole("button")[0], {
    key: "Delete",
  });
  await settle();
  expect(scm.gitDiscard).not.toHaveBeenCalled();

  await openDiff("beta.ts");
  fireEvent.click(await screen.findByRole("button", { name: "Discard hunk 1 of beta.ts" }));
  await settle();
  expect(scm.gitDiscardHunk).not.toHaveBeenCalled();
  expect(screen.getAllByText(unsaved, { exact: false }).length).toBeGreaterThan(0);

  fireEvent.click(button(await findRow("beta.ts"), "Stage beta.ts"));
  await waitFor(() => expect(scm.gitStage).toHaveBeenCalledWith(CWD, ["beta.ts"]));

  fireEvent.click(button(await findRow("gamma.ts"), "Discard gamma.ts"));
  await waitFor(() => expect(scm.gitDiscard).toHaveBeenCalledWith(CWD, ["gamma.ts"]));
});
