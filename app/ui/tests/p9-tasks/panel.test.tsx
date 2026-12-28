import { cleanup, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { ChatView } from "../../src/chat/ChatView";
import { mocks, resetApi } from "../workspace/helpers";
import { CHIP, chips, FINISHED, pushReady, pushTask, row, stubWindow, task } from "./fake-tasks";

vi.mock("../../src/api", async () => (await import("../workspace/helpers")).createApiMock());

await import("../../src/api");

function mount(key = "s-1") {
  render(<ChatView sessionKey={key} title="Chat" cwd="/fake/project" />);
  pushReady(key);
}

async function waitForChips(n: number) {
  await waitFor(() => expect(chips()).toHaveLength(n));
  return chips();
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

test("ambient_tasks_do_not_count", async () => {
  mount();
  pushTask(task({ taskId: "t1", description: "Fake build" }));
  pushTask(task({ taskId: "t2", description: "Fake watcher", ambient: true }));
  pushTask(task({ taskId: "t3", status: "completed", description: "Fake sweep", ambient: true }));

  const [chip] = await waitForChips(1);
  expect(chip).toHaveAccessibleName(/^Shell: Fake build/);
  expect(screen.queryByRole("button", { name: /Fake watcher/ })).not.toBeInTheDocument();
  expect(screen.queryByText(FINISHED)).not.toBeInTheDocument();
  expect(screen.queryByText(/^\+\d+ more$/)).not.toBeInTheDocument();

  fireEvent.click(chip as HTMLElement);
  const list = await screen.findByRole("list", { name: "Tasks" });
  const heading = await screen.findByText("Housekeeping");
  const regular = row(list, "Fake build");
  const watcher = screen.getByText("Fake watcher");
  const sweep = screen.getByText("Fake sweep");
  expect(follows(regular, heading)).toBe(true);
  expect(follows(heading, watcher)).toBe(true);
  expect(follows(heading, sweep)).toBe(true);
  expect(regular.contains(watcher)).toBe(false);
  expect(chips()).toHaveLength(1);
});

test("a_chip_opens_the_panel_at_its_task", async () => {
  mount();
  pushTask(task({ taskId: "t1", description: "Fake one" }));
  pushTask(task({ taskId: "t2", description: "Fake two" }));
  pushTask(task({ taskId: "t3", description: "Fake three" }));

  const shown = await waitForChips(3);
  expect(shown[1]).toHaveAccessibleName(/^Shell: Fake two/);
  expect(screen.queryByRole("list", { name: "Tasks" })).not.toBeInTheDocument();

  fireEvent.click(shown[1] as HTMLElement);
  const list = await screen.findByRole("list", { name: "Tasks" });
  await waitFor(() => {
    const target = row(list, "Fake two");
    expect(target.contains(document.activeElement)).toBe(true);
  });
  expect(row(list, "Fake one").contains(document.activeElement)).toBe(false);
  expect(row(list, "Fake three").contains(document.activeElement)).toBe(false);

  const toggle = screen
    .getAllByRole("button")
    .find((b) => b.getAttribute("aria-controls") && b.getAttribute("aria-expanded") === "true");
  expect(toggle).toBeDefined();
  const panel = document.getElementById(toggle?.getAttribute("aria-controls") ?? "");
  expect(panel === list || panel?.contains(list)).toBe(true);
});

test("finished_count_and_clear", async () => {
  mount();
  pushTask(task({ taskId: "t1", description: "Fake build" }));
  pushTask(task({ taskId: "t2", status: "completed", description: "Fake lint" }));
  pushTask(task({ taskId: "t3", status: "failed", description: "Fake deploy" }));

  expect(await screen.findByText("2 finished")).toBeInTheDocument();
  const [chip] = await waitForChips(1);
  fireEvent.click(chip as HTMLElement);
  const list = await screen.findByRole("list", { name: "Tasks" });
  expect(within(list).getAllByRole("listitem")).toHaveLength(3);

  fireEvent.click(screen.getByRole("button", { name: "Clear finished" }));
  await waitFor(() => expect(screen.queryByText(FINISHED)).not.toBeInTheDocument());
  await waitFor(() =>
    expect(
      within(screen.getByRole("list", { name: "Tasks" })).getAllByRole("listitem"),
    ).toHaveLength(1),
  );
  expect(screen.getByRole("button", { name: CHIP })).toHaveAccessibleName(/^Shell: Fake build/);
});
