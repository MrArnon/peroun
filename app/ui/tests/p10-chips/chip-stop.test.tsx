import { cleanup, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { ChatView } from "../../src/chat/ChatView";
import { chips, pushReady, pushTask, row, stubWindow, task } from "../p9-tasks/fake-tasks";
import { mocks, resetApi } from "../workspace/helpers";

vi.mock("../../src/api", async () => (await import("../workspace/helpers")).createApiMock());

await import("../../src/api");

const FAILED = "Could not stop the task.";
const STOP = /^Stop (Subagent|Shell|Workflow|Monitor|Task): /;

function mount(key = "s-1") {
  render(<ChatView sessionKey={key} title="Chat" cwd="/fake/project" />);
  pushReady(key);
}

async function waitForChips(n: number) {
  await waitFor(() => expect(chips()).toHaveLength(n));
  return chips();
}

const stops = () => screen.queryAllByRole("button", { name: STOP });

async function waitForStops(n: number) {
  await waitFor(() => expect(stops()).toHaveLength(n));
  return stops();
}

const follows = (a: Node, b: Node) =>
  (a.compareDocumentPosition(b) & Node.DOCUMENT_POSITION_FOLLOWING) !== 0;

beforeEach(() => {
  resetApi();
  mocks.agentStopTask = vi.fn().mockResolvedValue(undefined);
  mocks.agentBackgroundTasks = vi.fn().mockResolvedValue(true);
  stubWindow();
});

afterEach(cleanup);

test("a_chip_stops_its_task", async () => {
  mount();
  pushTask(task({ taskId: "t-fake-1", description: "Fake build" }));
  pushTask(task({ taskId: "t-fake-2", description: "Fake lint" }));
  await waitForChips(2);
  await waitForStops(2);

  fireEvent.click(screen.getByRole("button", { name: /^Stop Shell: Fake build/ }));
  await waitFor(() => expect(mocks.agentStopTask).toHaveBeenCalledTimes(1));
  expect(mocks.agentStopTask).toHaveBeenCalledWith("s-1", "t-fake-1");
  expect(screen.queryByRole("list", { name: "Tasks" })).not.toBeInTheDocument();
  expect(screen.queryByText(FAILED)).not.toBeInTheDocument();

  fireEvent.click(screen.getByRole("button", { name: /^Stop Shell: Fake lint/ }));
  await waitFor(() => expect(mocks.agentStopTask).toHaveBeenCalledTimes(2));
  expect(mocks.agentStopTask).toHaveBeenLastCalledWith("s-1", "t-fake-2");
});

test("the_chip_body_still_opens_the_panel", async () => {
  mount();
  pushTask(task({ taskId: "t-fake-1", description: "Fake one" }));
  pushTask(task({ taskId: "t-fake-2", description: "Fake two" }));
  const shown = await waitForChips(2);
  await waitForStops(2);

  const chip = screen.getByRole("button", { name: /^Shell: Fake two/ });
  expect(shown).toContain(chip);
  fireEvent.click(chip);
  const list = await screen.findByRole("list", { name: "Tasks" });
  await waitFor(() => {
    expect(row(list, "Fake two").contains(document.activeElement)).toBe(true);
  });
  expect(mocks.agentStopTask).not.toHaveBeenCalled();
});

test("a_failed_stop_says_so", async () => {
  mocks.agentStopTask = vi.fn().mockRejectedValue(new Error("fake stop failure"));
  mount();
  pushTask(task({ taskId: "t-fake-1", description: "Fake build" }));
  await waitForChips(1);
  const [stop] = await waitForStops(1);

  fireEvent.click(stop as HTMLElement);
  const said = await screen.findByText(FAILED);
  expect(said.closest('[role="status"], [aria-live]')).not.toBeNull();
  expect(mocks.agentStopTask).toHaveBeenCalledWith("s-1", "t-fake-1");
  expect(chips()).toHaveLength(1);
});

test("stop_buttons_are_named", async () => {
  mount();
  pushTask(task({ taskId: "t-fake-1", description: "Fake build" }));
  pushTask(
    task({
      taskId: "t-fake-2",
      kind: "subagent",
      subagentType: "fake-reviewer",
      description: "Fake review",
    }),
  );
  pushTask(
    task({
      taskId: "t-fake-3",
      kind: "workflow",
      workflowName: "fake-flow",
      description: "Fake flow",
    }),
  );
  pushTask(task({ taskId: "t-fake-4", status: "completed", description: "Fake done" }));
  const shown = await waitForChips(3);
  const named = await waitForStops(3);

  for (const label of ["Shell: Fake build", "Subagent: fake-reviewer", "Workflow: fake-flow"]) {
    const chip = screen.getByRole("button", { name: new RegExp(`^${label}`) });
    const stop = screen.getByRole("button", { name: new RegExp(`^Stop ${label}`) });
    expect(shown, label).toContain(chip);
    expect(named, label).toContain(stop);
    expect(chip.contains(stop), label).toBe(false);
    expect(stop.contains(chip), label).toBe(false);
    expect(follows(chip, stop), label).toBe(true);
  }
  expect(screen.queryByRole("button", { name: /^Stop Shell: Fake done/ })).toBeNull();
});
