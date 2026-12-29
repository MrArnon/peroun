import { act, cleanup, fireEvent, screen, waitFor, within } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import * as scm from "../../src/changes/scmApi";
import { repoChanged } from "../../src/workspace/repoSignal";
import {
  allowed,
  branchButton,
  CWD,
  done,
  elementWithText,
  mountReady,
  openMenuHaving,
  publishButton,
  pullButton,
  pushButton,
  pushOrPublish,
  queryItem,
  queryPushButton,
  refused,
  repoState,
  repoStateCalls,
  resetAll,
  stepIdOf,
  tooltipOf,
  UNSTAGED,
} from "./support";

vi.mock("../../src/api");
vi.mock("../../src/editor/editorApi");
vi.mock("../../src/changes/scmApi");
vi.mock("../../src/workspace/repoSignal", { spy: true });

beforeEach(() => {
  resetAll();
  vi.mocked(repoChanged).mockClear();
});

afterEach(() => {
  cleanup();
  vi.restoreAllMocks();
});

const signals = () =>
  vi.mocked(repoChanged).mock.calls.filter((c: unknown[]) => c[0] === CWD).length;

const countsText = () =>
  [...document.body.querySelectorAll<HTMLElement>("*")].some((el) =>
    /↑\s*\d+\s*↓\s*\d+/.test(el.textContent ?? ""),
  );

test("counts_and_their_tooltip", async () => {
  resetAll({ state: repoState({ ahead: 2, behind: 1 }) });
  const { rerender, view } = await mountReady();
  await waitFor(() => expect(elementWithText("↑2 ↓1")).not.toBeNull());
  expect(tooltipOf(elementWithText("↑2 ↓1") as HTMLElement)).toBe(
    "2 to push, 1 to pull, against origin/main as of the last fetch",
  );
  expect(pushButton()).toHaveAccessibleName("Push, 2 to push");

  vi.mocked(scm.gitRepoState).mockResolvedValue(repoState({ ahead: 3, behind: 0 }));
  const before = repoStateCalls();
  rerender(view(false));
  rerender(view(true));
  await waitFor(() => expect(repoStateCalls()).toBeGreaterThan(before));
  await waitFor(() => expect(elementWithText("↑3 ↓0")).not.toBeNull());
  expect(tooltipOf(elementWithText("↑3 ↓0") as HTMLElement)).toBe(
    "3 to push, 0 to pull, against origin/main as of the last fetch",
  );
  expect(scm.gitFetch).not.toHaveBeenCalled();

  cleanup();
  resetAll({ state: repoState({ branch: "fake-beta", upstream: null, ahead: 0, behind: 0 }) });
  await mountReady("k-no-upstream");
  await act(async () => {});
  expect(countsText()).toBe(false);
});

test("publish_when_no_upstream", async () => {
  resetAll({ state: repoState({ branch: "fake-beta", upstream: null }) });
  await mountReady();
  expect(queryPushButton()).toBeNull();
  const publish = publishButton();
  allowed(publish);
  const before = repoStateCalls();
  fireEvent.click(publish);
  await waitFor(() => expect(scm.gitPush).toHaveBeenCalledTimes(1));
  const [cwd, remote, stepId] = vi.mocked(scm.gitPush).mock.calls[0];
  expect(cwd).toBe(CWD);
  expect([null, "origin"]).toContain(remote);
  expect(typeof stepId).toBe("string");
  await waitFor(() => expect(repoStateCalls()).toBeGreaterThan(before));
  expect(repoChanged).toHaveBeenCalledWith(CWD);
});

test("several_remotes_ask_which", async () => {
  resetAll({
    state: repoState({ branch: "fake-beta", upstream: null, remotes: ["origin", "fake-second"] }),
  });
  await mountReady();
  fireEvent.click(publishButton());
  await act(async () => {});
  expect(scm.gitPush).not.toHaveBeenCalled();
  const second = queryItem(/^fake-second$/) ?? (await openMenuHaving(/^fake-second$/));
  expect(queryItem(/^origin$/)).not.toBeNull();
  expect(scm.gitPush).not.toHaveBeenCalled();
  fireEvent.click(second);
  await waitFor(() =>
    expect(scm.gitPush).toHaveBeenCalledWith(CWD, "fake-second", expect.any(String)),
  );
});

test("push_pull_fetch_call_the_core_and_refresh", async () => {
  resetAll({ state: repoState({ ahead: 1, behind: 1 }), entries: UNSTAGED });
  vi.mocked(scm.gitPull).mockResolvedValue(done("Fast-forwarded to 0000002"));
  await mountReady();

  let before = repoStateCalls();
  fireEvent.click(pushButton());
  await waitFor(() => expect(scm.gitPush).toHaveBeenCalledWith(CWD, null, expect.any(String)));
  expect(await screen.findByText("Pushed")).toBeInTheDocument();
  await waitFor(() => expect(repoStateCalls()).toBeGreaterThan(before));
  await waitFor(() => expect(signals()).toBe(1));

  before = repoStateCalls();
  await waitFor(() => allowed(pullButton()));
  fireEvent.click(pullButton());
  await waitFor(() => expect(scm.gitPull).toHaveBeenCalledWith(CWD, expect.any(String)));
  expect(await screen.findByText("Fast-forwarded to 0000002")).toBeInTheDocument();
  await waitFor(() => expect(repoStateCalls()).toBeGreaterThan(before));
  await waitFor(() => expect(signals()).toBe(2));

  before = repoStateCalls();
  fireEvent.click(await openMenuHaving("Fetch"));
  await waitFor(() => expect(scm.gitFetch).toHaveBeenCalledWith(CWD, expect.any(String)));
  expect(await screen.findByText("Fetched")).toBeInTheDocument();
  await waitFor(() => expect(repoStateCalls()).toBeGreaterThan(before));
  await waitFor(() => expect(signals()).toBe(3));

  const ids = [stepIdOf(scm.gitPush), stepIdOf(scm.gitPull), stepIdOf(scm.gitFetch)];
  expect(new Set(ids).size).toBe(3);

  before = repoStateCalls();
  const show =
    screen.queryByRole("radiogroup", { name: "Show" }) ??
    screen.getByRole("group", { name: "Show" });
  fireEvent.click(within(show).getByRole("radio", { name: /^Not staged\b/ }));
  const stageAll = await screen.findByRole("button", { name: "Stage all" });
  await waitFor(() => allowed(stageAll));
  fireEvent.click(stageAll);
  await waitFor(() => expect(scm.gitStage).toHaveBeenCalled());
  await waitFor(() => expect(repoStateCalls()).toBeGreaterThan(before));
});

test("push_and_pull_states_say_why", async () => {
  resetAll({ state: repoState({ branch: null, head: "1a2b3c4", upstream: null }) });
  await mountReady();
  expect(branchButton("Detached at 1a2b3c4")).toBeInTheDocument();
  refused(pushOrPublish(), "Not on a branch");
  refused(pullButton(), "Not on a branch");
  fireEvent.click(pushOrPublish());
  fireEvent.click(pullButton());
  await act(async () => {});
  expect(scm.gitPush).not.toHaveBeenCalled();
  expect(scm.gitPull).not.toHaveBeenCalled();

  cleanup();
  resetAll({
    state: repoState({ branch: "main", head: null, unborn: true, upstream: null }),
  });
  await mountReady("k-unborn");
  expect(branchButton("No commits yet on main")).toBeInTheDocument();
  refused(pushOrPublish(), "No commits yet");
  refused(pullButton(), /^(No commits yet|This branch has no upstream)$/);
  fireEvent.click(pushOrPublish());
  await act(async () => {});
  expect(scm.gitPush).not.toHaveBeenCalled();

  cleanup();
  resetAll({ state: repoState({ branch: "fake-beta", upstream: null }) });
  await mountReady("k-unpublished");
  refused(pullButton(), "This branch has no upstream");
  allowed(publishButton());

  cleanup();
  resetAll({ state: repoState({ ahead: 0, behind: 0 }) });
  await mountReady("k-even");
  expect(branchButton("main")).toBeInTheDocument();
  allowed(pushButton());
  allowed(pullButton());
});
