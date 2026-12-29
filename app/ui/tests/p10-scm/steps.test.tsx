import { act, cleanup, fireEvent, screen, waitFor } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import type { GitStep } from "../../src/api";
import * as scm from "../../src/changes/scmApi";
import {
  alertWith,
  CANCELLED,
  CWD,
  commitButton,
  deferred,
  done,
  failed,
  linesOf,
  messageBox,
  mount,
  mountReady,
  onOpenTerminal,
  openBranchMenu,
  outputLog,
  pullButton,
  pushButton,
  refused,
  repoState,
  resetAll,
  stepIdOf,
  typeMessage,
} from "./support";

vi.mock("../../src/api");
vi.mock("../../src/editor/editorApi");
vi.mock("../../src/changes/scmApi");
vi.mock("../../src/workspace/repoSignal", { spy: true });

beforeEach(() => {
  resetAll();
});

afterEach(() => {
  vi.useRealTimers();
  cleanup();
  vi.restoreAllMocks();
});

const flush = () => act(async () => {});
const advance = (ms: number) =>
  act(() => {
    vi.advanceTimersByTime(ms);
  });
const terminalButton = () => screen.queryByRole("button", { name: "Open a terminal here" });

test("a_long_step_shows_stop_after_two_seconds", async () => {
  await mountReady();
  typeMessage("Fake subject");
  const step = deferred<GitStep>();
  vi.mocked(scm.gitCommit).mockReturnValue(step.promise);

  vi.useFakeTimers();
  fireEvent.click(commitButton());
  await flush();
  expect(scm.gitCommit).toHaveBeenCalledTimes(1);
  refused(commitButton());

  await advance(1_999);
  expect(screen.queryByText(/Committing…/)).toBeNull();
  expect(screen.queryByRole("button", { name: "Stop" })).toBeNull();
  await advance(1);
  expect(screen.getByText(/Committing…/)).toBeInTheDocument();
  expect(screen.getByRole("button", { name: "Stop" })).toBeInTheDocument();

  await act(async () => {
    step.resolve(done("Committed 0000002 Fake subject", "[main 0000002] Fake subject"));
  });
  await flush();
  expect(screen.queryByText(/Committing…/)).toBeNull();
  expect(screen.queryByRole("button", { name: "Stop" })).toBeNull();
  expect(screen.getByText("Committed 0000002 Fake subject")).toBeInTheDocument();
  expect(messageBox().value).toBe("");

  await advance(7_999);
  expect(screen.getByText("Committed 0000002 Fake subject")).toBeInTheDocument();
  await advance(1);
  expect(screen.queryByText("Committed 0000002 Fake subject")).toBeNull();
  expect(screen.getByRole("button", { name: "Show output" })).toBeInTheDocument();

  vi.useRealTimers();
  const log = await outputLog();
  expect(log).toHaveTextContent("[main 0000002] Fake subject");
});

test("stop_cancels_the_step", async () => {
  await mountReady();
  const step = deferred<GitStep>();
  vi.mocked(scm.gitPush).mockReturnValue(step.promise);

  vi.useFakeTimers();
  fireEvent.click(pushButton());
  await flush();
  const first = stepIdOf(scm.gitPush);
  await advance(2_000);
  expect(screen.getByText(/Pushing…/)).toBeInTheDocument();
  fireEvent.click(screen.getByRole("button", { name: "Stop" }));
  await flush();
  expect(scm.gitStepCancel).toHaveBeenCalledWith(first);

  await act(async () => {
    step.resolve(CANCELLED);
  });
  await flush();
  expect(screen.queryAllByRole("alert")).toHaveLength(0);
  expect(screen.queryByText(/Pushing…/)).toBeNull();

  vi.mocked(scm.gitPull).mockReturnValue(new Promise<GitStep>(() => {}));
  fireEvent.click(pullButton());
  await flush();
  await advance(2_000);
  expect(screen.getByText(/Pulling…/)).toBeInTheDocument();
  fireEvent.click(screen.getByRole("button", { name: "Stop" }));
  await flush();
  const second = stepIdOf(scm.gitPull);
  expect(second).not.toBe(first);
  expect(scm.gitStepCancel).toHaveBeenLastCalledWith(second);
});

test("a_hook_failure_names_the_hook_and_shows_output", async () => {
  const lines = linesOf("preCommitFails");
  vi.mocked(scm.gitCommit).mockResolvedValue(
    failed("hook", "The `pre-commit` hook stopped the commit", lines.join("\n"), "pre-commit"),
  );
  await mountReady();
  typeMessage("Fake subject");
  fireEvent.click(commitButton());

  const alert = await alertWith("The `pre-commit` hook stopped the commit");
  expect(alert).toHaveTextContent("The `pre-commit` hook stopped the commit");
  const log = await outputLog();
  const text = log.textContent ?? "";
  let at = -1;
  for (const line of lines) {
    const next = text.indexOf(line, at + 1);
    expect(next).toBeGreaterThan(at);
    at = next;
  }
  expect(terminalButton()).toBeNull();
  expect(messageBox().value).toBe("Fake subject");
});

test("a_sign_in_failure_offers_a_terminal", async () => {
  vi.mocked(scm.gitPush).mockResolvedValue(
    failed("signIn", "Fake sign-in reason", linesOf("sshPermissionDenied").join("\n")),
  );
  await mountReady();
  fireEvent.click(pushButton());
  await alertWith("Fake sign-in reason");
  fireEvent.click(await screen.findByRole("button", { name: "Open a terminal here" }));
  expect(onOpenTerminal).toHaveBeenCalledWith(CWD);
  expect(await outputLog()).toHaveTextContent("Permission denied (publickey).");

  cleanup();
  resetAll();
  vi.mocked(scm.gitPush).mockResolvedValue(
    failed(
      "other",
      "Git needs to sign in to this remote; sign in once from a terminal",
      "fake output",
    ),
  );
  await mountReady("k-other");
  fireEvent.click(pushButton());
  await alertWith("Git needs to sign in to this remote");
  await flush();
  expect(terminalButton()).toBeNull();

  cleanup();
  resetAll();
  vi.mocked(scm.gitPush).mockResolvedValue(failed("rejected", "Fake rejected", "fake output"));
  await mountReady("k-rejected");
  fireEvent.click(pushButton());
  await alertWith("Fake rejected");
  await flush();
  expect(terminalButton()).toBeNull();
});

test("a_diverged_pull_offers_a_terminal", async () => {
  vi.mocked(scm.gitPull).mockResolvedValue(
    failed("diverged", "Fake diverged reason", linesOf("pullDiverged").join("\n")),
  );
  await mountReady();
  fireEvent.click(pullButton());
  await alertWith("Fake diverged reason");
  fireEvent.click(await screen.findByRole("button", { name: "Open a terminal here" }));
  expect(onOpenTerminal).toHaveBeenCalledWith(CWD);
  expect(await outputLog()).toHaveTextContent("Diverging branches can't be fast-forwarded");
});

test("empty_and_error_states_have_a_line", async () => {
  resetAll({
    state: repoState({ branch: "main", head: null, unborn: true, upstream: null }),
    branches: { branches: [], truncated: false },
  });
  await mountReady();
  await openBranchMenu("No commits yet on main");
  expect(await screen.findByText("No branches yet")).toBeInTheDocument();

  cleanup();
  resetAll();
  vi.mocked(scm.gitRepoState).mockRejectedValue("Git failed: fake line");
  mount("k-failed");
  expect(await screen.findByText("Could not read this repository")).toBeInTheDocument();

  cleanup();
  resetAll();
  vi.mocked(scm.gitRepoState).mockRejectedValue("Git was not found");
  mount("k-no-git");
  expect(await screen.findByText("Git was not found")).toBeInTheDocument();
  await waitFor(() => expect(screen.queryByText("Could not read this repository")).toBeNull());
});
