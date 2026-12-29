import { act, cleanup, fireEvent, screen, waitFor } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import * as scm from "../../src/changes/scmApi";
import { COMMIT_MESSAGE_MAX } from "../../src/changes/scmApi";
import { repoChanged } from "../../src/workspace/repoSignal";
import {
  alertWith,
  allowed,
  amendBox,
  CWD,
  commitButton,
  done,
  failed,
  messageBox,
  modEnter,
  mountReady,
  openMenuHaving,
  pushButton,
  refused,
  repoState,
  repoStateCalls,
  resetAll,
  STAGED,
  setPlatform,
  stepIdOf,
  typeMessage,
  UNSTAGED,
} from "./support";

vi.mock("../../src/api");
vi.mock("../../src/editor/editorApi");
vi.mock("../../src/changes/scmApi");
vi.mock("../../src/workspace/repoSignal", { spy: true });

beforeEach(() => {
  resetAll();
  setPlatform(false);
  vi.mocked(repoChanged).mockClear();
});

afterEach(() => {
  cleanup();
  vi.restoreAllMocks();
});

test("commit_box_commits_with_mod_enter", async () => {
  vi.mocked(scm.gitCommit).mockResolvedValue(done("Committed 0000002 Fake subject"));
  await mountReady();
  expect(messageBox().tagName).toBe("TEXTAREA");
  allowed(amendBox());

  typeMessage("Fake subject\n\nFake body");
  fireEvent.keyDown(messageBox(), { key: "Enter", code: "Enter" });
  expect(scm.gitCommit).not.toHaveBeenCalled();

  vi.mocked(scm.gitRepoState).mockResolvedValue(repoState({ ahead: 1 }));
  const before = repoStateCalls();
  modEnter(false);
  await waitFor(() =>
    expect(scm.gitCommit).toHaveBeenCalledWith(
      CWD,
      "Fake subject\n\nFake body",
      false,
      expect.any(String),
    ),
  );
  expect(stepIdOf(scm.gitCommit).length).toBeGreaterThan(0);
  expect(await screen.findByText("Committed 0000002 Fake subject")).toBeInTheDocument();
  await waitFor(() => expect(messageBox().value).toBe(""));
  await waitFor(() => expect(repoStateCalls()).toBeGreaterThan(before));
  expect(repoChanged).toHaveBeenCalledWith(CWD);

  await waitFor(() => expect(pushButton()).toHaveAccessibleName("Push, 1 to push"));
  expect(pushButton().textContent).toContain("↑1");

  cleanup();
  resetAll();
  setPlatform(true);
  await mountReady("k-mac");
  typeMessage("Fake mac subject");
  modEnter(true);
  await waitFor(() =>
    expect(scm.gitCommit).toHaveBeenCalledWith(CWD, "Fake mac subject", false, expect.any(String)),
  );

  vi.mocked(scm.gitCommit).mockClear();
  typeMessage("a".repeat(COMMIT_MESSAGE_MAX));
  modEnter(true);
  await waitFor(() => expect(scm.gitCommit).toHaveBeenCalledTimes(1));
  expect(vi.mocked(scm.gitCommit).mock.calls[0][1]).toHaveLength(COMMIT_MESSAGE_MAX);

  vi.mocked(scm.gitCommit).mockClear();
  await waitFor(() => expect(messageBox().value).toBe(""));
  const tooLong = `${"é".repeat(COMMIT_MESSAGE_MAX / 2)}x`;
  expect(new TextEncoder().encode(tooLong).length).toBe(COMMIT_MESSAGE_MAX + 1);
  typeMessage(tooLong);
  modEnter(true);
  fireEvent.click(commitButton());
  await act(async () => {});
  expect(scm.gitCommit).not.toHaveBeenCalled();
});

test("commit_disabled_without_staged_changes", async () => {
  resetAll({ entries: UNSTAGED });
  await mountReady();
  typeMessage("Fake subject");
  await waitFor(() => refused(commitButton(), "Stage changes to commit"));
  fireEvent.click(commitButton());
  modEnter();
  await act(async () => {});
  expect(scm.gitCommit).not.toHaveBeenCalled();

  fireEvent.click(amendBox());
  await waitFor(() => allowed(commitButton()));
  fireEvent.click(commitButton());
  await waitFor(() =>
    expect(scm.gitCommit).toHaveBeenCalledWith(CWD, "Fake subject", true, expect.any(String)),
  );

  cleanup();
  resetAll({ entries: STAGED });
  vi.mocked(scm.gitCommit).mockClear();
  await mountReady("k-blank");
  typeMessage("   \n\t \n");
  await waitFor(() => refused(commitButton()));
  modEnter();
  fireEvent.click(commitButton());
  await act(async () => {});
  expect(scm.gitCommit).not.toHaveBeenCalled();

  typeMessage("# Fake subject kept by git");
  await waitFor(() => allowed(commitButton()));
  modEnter();
  await waitFor(() =>
    expect(scm.gitCommit).toHaveBeenCalledWith(
      CWD,
      "# Fake subject kept by git",
      false,
      expect.any(String),
    ),
  );
});

test("amend_fills_and_restores_the_message", async () => {
  await mountReady();
  expect(messageBox().value).toBe("");
  fireEvent.click(amendBox());
  await waitFor(() => expect(messageBox().value).toBe("Fake last subject\n\nFake last body"));
  expect(amendBox()).toBeChecked();
  fireEvent.click(amendBox());
  await waitFor(() => expect(messageBox().value).toBe(""));

  typeMessage("Fake draft");
  fireEvent.click(amendBox());
  await waitFor(() => expect(amendBox()).toBeChecked());
  expect(messageBox().value).toBe("Fake draft");
  fireEvent.click(amendBox());
  await waitFor(() => expect(amendBox()).not.toBeChecked());
  expect(messageBox().value).toBe("Fake draft");

  fireEvent.click(amendBox());
  await waitFor(() => expect(amendBox()).toBeChecked());
  modEnter();
  await waitFor(() =>
    expect(scm.gitCommit).toHaveBeenCalledWith(CWD, "Fake draft", true, expect.any(String)),
  );

  cleanup();
  resetAll({
    state: repoState({ head: null, unborn: true, upstream: null, lastMessage: null }),
  });
  vi.mocked(scm.gitCommit).mockClear();
  await mountReady("k-unborn");
  typeMessage("Fake first subject");
  fireEvent.click(amendBox());
  await act(async () => {});
  const amendRefused = amendBox().getAttribute("aria-disabled") === "true";
  const commitRefused = commitButton().getAttribute("aria-disabled") === "true";
  expect(amendRefused || commitRefused).toBe(true);
  fireEvent.click(commitButton());
  modEnter();
  await act(async () => {});
  expect(scm.gitCommit).not.toHaveBeenCalledWith(CWD, expect.anything(), true, expect.anything());
});

test("an_operation_in_progress_disables_commit", async () => {
  resetAll({ state: repoState({ operation: "rebase" }) });
  await mountReady();
  typeMessage("Fake subject");
  await waitFor(() => refused(commitButton(), "A rebase is in progress; finish it in a terminal"));
  modEnter();
  fireEvent.click(commitButton());
  await act(async () => {});
  expect(scm.gitCommit).not.toHaveBeenCalled();

  for (const operation of ["cherry-pick", "revert", "bisect"] as const) {
    cleanup();
    resetAll({ state: repoState({ operation }) });
    await mountReady(`k-${operation}`);
    typeMessage("Fake subject");
    await waitFor(() =>
      refused(commitButton(), /^An? [\w-]+ is in progress; finish it in a terminal$/),
    );
    modEnter();
    await act(async () => {});
    expect(scm.gitCommit).not.toHaveBeenCalled();
  }

  cleanup();
  resetAll({
    state: repoState({ operation: "merge", mergeMessage: "Merge branch 'fake-beta'\n" }),
  });
  await mountReady("k-merge");
  await waitFor(() => expect(messageBox().value).toBe("Merge branch 'fake-beta'\n"));
  allowed(commitButton());
  modEnter();
  await waitFor(() =>
    expect(scm.gitCommit).toHaveBeenCalledWith(
      CWD,
      "Merge branch 'fake-beta'\n",
      false,
      expect.any(String),
    ),
  );
});

test("stage_all_and_commit", async () => {
  resetAll({ entries: UNSTAGED });
  await mountReady();
  typeMessage("Fake subject");
  const both = await screen.findByRole("button", { name: "Stage all and commit" });
  fireEvent.click(both);
  await waitFor(() =>
    expect(scm.gitCommit).toHaveBeenCalledWith(CWD, "Fake subject", false, expect.any(String)),
  );
  expect(scm.gitStage).toHaveBeenCalledWith(
    CWD,
    expect.arrayContaining(["src/fake-a.ts", "fake-new.txt"]),
  );
  const staged = vi.mocked(scm.gitStage).mock.invocationCallOrder[0];
  const committed = vi.mocked(scm.gitCommit).mock.invocationCallOrder[0];
  expect(staged).toBeLessThan(committed);

  cleanup();
  resetAll({ entries: STAGED });
  await mountReady("k-staged");
  typeMessage("Fake subject");
  await waitFor(() => allowed(commitButton()));
  expect(screen.queryByRole("button", { name: "Stage all and commit" })).toBeNull();
});

test("commit_and_push", async () => {
  vi.mocked(scm.gitCommit).mockResolvedValue(done("Committed 0000002 Fake subject"));
  await mountReady();
  typeMessage("Fake subject");
  await waitFor(() => allowed(commitButton()));
  fireEvent.click(await openMenuHaving("Commit and push", commitButton));
  await waitFor(() => expect(scm.gitPush).toHaveBeenCalledWith(CWD, null, expect.any(String)));
  expect(scm.gitCommit).toHaveBeenCalledWith(CWD, "Fake subject", false, expect.any(String));
  expect(vi.mocked(scm.gitCommit).mock.invocationCallOrder[0]).toBeLessThan(
    vi.mocked(scm.gitPush).mock.invocationCallOrder[0],
  );
  expect(stepIdOf(scm.gitPush)).not.toBe(stepIdOf(scm.gitCommit));

  cleanup();
  resetAll();
  vi.mocked(scm.gitPush).mockResolvedValue(
    failed("rejected", "Fake rejected reason", "fake rejected output"),
  );
  await mountReady("k-rejected");
  typeMessage("Fake subject");
  await waitFor(() => allowed(commitButton()));
  fireEvent.click(await openMenuHaving("Commit and push", commitButton));
  await alertWith("Fake rejected reason");
  expect(scm.gitCommit).toHaveBeenCalled();
});

test("disabled_controls_keep_focus", async () => {
  resetAll({ entries: UNSTAGED, state: repoState({ branch: "fake-beta", upstream: null }) });
  await mountReady();
  typeMessage("Fake subject");
  await waitFor(() => refused(commitButton(), "Stage changes to commit"));
  const commit = commitButton();
  commit.focus();
  expect(document.activeElement).toBe(commit);
  fireEvent.keyDown(commit, { key: "Enter", code: "Enter" });
  fireEvent.keyDown(commit, { key: " ", code: "Space" });
  fireEvent.click(commit);
  await act(async () => {});
  expect(scm.gitCommit).not.toHaveBeenCalled();
  expect(scm.gitStage).not.toHaveBeenCalled();

  const pull = screen.getByRole("button", { name: /^Pull\b/ });
  refused(pull, "This branch has no upstream");
  pull.focus();
  expect(document.activeElement).toBe(pull);
  fireEvent.click(pull);
  await act(async () => {});
  expect(scm.gitPull).not.toHaveBeenCalled();
});
