import "@testing-library/jest-dom/vitest";
import { act, cleanup, render, screen, waitFor, within } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { cancelContinue, scheduleContinue } from "../../src/chat/limitContinue";
import { useActivityReport } from "../../src/workspace/activityReport";
import { setContinues } from "../../src/workspace/continuesList";
import { initialWorkspace, type WorkspaceState } from "../../src/workspace/store";
import { loadQuitDialog, p13Api, type Ref, title } from "../p13-quit/helpers";
import { mocks, resetApi } from "../workspace/helpers";

vi.mock("../../src/api", async () => (await import("../workspace/helpers")).createApiMock());
await import("../../src/api");

type Report = { sessions: Ref[]; keepAwake: boolean; quitGuard: boolean };
const last = () => mocks.activityReport.mock.calls.at(-1)?.[0] as Report | undefined;

const KEY = "s-fake-continue";
const AT = new Date(2030, 0, 1, 14, 5).getTime();

function Host() {
  useActivityReport(initialWorkspace() as WorkspaceState, (key) => `Fake chat ${key}`);
  return null;
}

beforeEach(() => {
  resetApi();
  p13Api();
  setContinues([]);
  localStorage.clear();
});

afterEach(() => {
  cleanup();
  cancelContinue(KEY);
  setContinues([]);
  vi.restoreAllMocks();
});

test("a_queued_continue_keeps_awake_and_guards_quit", async () => {
  render(<Host />);
  await waitFor(() => expect(last()).toBeDefined());
  expect(last()?.sessions).toEqual([]);

  act(() => scheduleContinue(KEY, AT, "", "fake-limit"));
  await waitFor(() => expect(last()?.sessions).toHaveLength(1));
  const report = last() as Report;
  expect(report.sessions[0]).toMatchObject({
    key: KEY,
    name: `Fake chat ${KEY}`,
    kind: "chat",
    state: "continue",
    at: AT,
  });
  expect(report.keepAwake).toBe(true);
  expect(report.quitGuard).toBe(true);

  const QuitDialog = await loadQuitDialog();
  render(<QuitDialog sessions={report.sessions} onKeep={() => {}} onQuit={() => {}} />);
  const dialog = await screen.findByRole("alertdialog", { name: title(1) });
  expect(within(dialog).getByRole("listitem")).toHaveTextContent(
    `Fake chat ${KEY}: continues at 14:05`,
  );
});
