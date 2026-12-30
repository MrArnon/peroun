import { act, cleanup, fireEvent, screen, waitFor } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import type { GitStep } from "../../src/api";
import * as scm from "../../src/changes/scmApi";
import { repoChanged } from "../../src/workspace/repoSignal";
import {
  CANCELLED,
  CWD,
  commitButton,
  deferred,
  done,
  failed,
  mountReady,
  pullButton,
  resetAll,
  typeMessage,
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
  vi.useRealTimers();
  cleanup();
  vi.restoreAllMocks();
});

const flush = () => act(async () => {});

test("a_stopped_step_still_refreshes_the_repository", async () => {
  await mountReady();
  const step = deferred<GitStep>();
  vi.mocked(scm.gitPull).mockReturnValue(step.promise);
  fireEvent.click(pullButton());
  await flush();
  vi.mocked(repoChanged).mockClear();
  await act(async () => {
    step.resolve(CANCELLED);
  });
  await waitFor(() => expect(repoChanged).toHaveBeenCalledWith(CWD));
  expect(screen.queryAllByRole("alert")).toHaveLength(0);
});

test("stop_while_staging_skips_the_commit", async () => {
  resetAll({ entries: UNSTAGED });
  await mountReady();
  typeMessage("Fake subject");
  const staging = deferred<GitStep>();
  vi.mocked(scm.gitStage).mockReturnValue(staging.promise);
  const both = await screen.findByRole("button", { name: "Stage all and commit" });
  vi.useFakeTimers();
  fireEvent.click(both);
  await flush();
  expect(scm.gitStage).toHaveBeenCalledTimes(1);
  await act(() => {
    vi.advanceTimersByTime(2_000);
  });
  fireEvent.click(screen.getByRole("button", { name: "Stop" }));
  await flush();
  expect(scm.gitStepCancel).toHaveBeenCalledTimes(1);
  await act(async () => {
    staging.resolve(done());
  });
  await flush();
  expect(scm.gitCommit).not.toHaveBeenCalled();
  expect(screen.queryAllByRole("alert")).toHaveLength(0);
});

test("a_second_press_while_starting_runs_one_step", async () => {
  await mountReady();
  typeMessage("Fake subject");
  const step = deferred<GitStep>();
  vi.mocked(scm.gitCommit).mockReturnValue(step.promise);
  const button = commitButton();
  act(() => {
    fireEvent.click(button);
    fireEvent.click(button);
  });
  await flush();
  expect(scm.gitCommit).toHaveBeenCalledTimes(1);
  await act(async () => {
    step.resolve(failed("other", "Fake reason"));
  });
});
