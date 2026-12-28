// @ts-expect-error the UI's types leave out Node.js
import { readFileSync } from "node:fs";
import { act, cleanup, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import type { AgentEvent, TaskInfo } from "../../src/agent-types";
import { ChatView } from "../../src/chat/ChatView";
import { listeners, mocks, resetApi } from "../workspace/helpers";

vi.mock("../../src/api", async () => (await import("../workspace/helpers")).createApiMock());

await import("../../src/api");

const STRIP = /^\d+ tasks? (running|finished)$/;

function task(overrides: Partial<TaskInfo> = {}): TaskInfo {
  return {
    taskId: "t1",
    status: "running",
    description: "Fake build",
    kind: "shell",
    subagentType: null,
    toolUseId: null,
    backgrounded: false,
    lastToolName: null,
    summary: null,
    tokens: null,
    toolUses: null,
    durationMs: null,
    typeWord: null,
    workflowName: null,
    ambient: false,
    parentTaskId: null,
    ...overrides,
  };
}

function mount(key = "s-1") {
  render(<ChatView sessionKey={key} title="Chat" cwd="/fake/project" />);
  push(
    {
      kind: "ready",
      agentSessionId: "fake-agent-session",
      model: "fake-model",
      permissionMode: "default",
      cwd: "/fake/project",
      mcpServers: [],
      slashCommands: [],
    },
    key,
  );
}

function push(event: AgentEvent, key = "s-1") {
  act(() => {
    listeners.agentEvent?.({ sessionKey: key, event });
  });
}

const pushTask = (t: TaskInfo, key = "s-1") => push({ kind: "task", task: t }, key);

async function openPanel() {
  const strip = screen.getByRole("button", { name: STRIP });
  if (strip.getAttribute("aria-expanded") !== "true") fireEvent.click(strip);
  return screen.findByRole("list", { name: "Tasks" });
}

function row(list: HTMLElement, description: string): HTMLElement {
  const item = within(list)
    .getAllByRole("listitem")
    .find((li) => li.textContent?.includes(description));
  if (!item) throw new Error(`no row for ${description}`);
  return item;
}

beforeEach(() => {
  resetApi();
  mocks.agentStopTask = vi.fn().mockResolvedValue(undefined);
  mocks.agentBackgroundTasks = vi.fn().mockResolvedValue(true);
  if (!window.matchMedia) {
    Object.defineProperty(window, "matchMedia", {
      configurable: true,
      writable: true,
      value: (query: string) => ({
        matches: false,
        media: query,
        addEventListener: () => {},
        removeEventListener: () => {},
        addListener: () => {},
        removeListener: () => {},
      }),
    });
  }
});

afterEach(cleanup);

test("strip_counts_tasks", () => {
  mount();
  expect(screen.queryByRole("button", { name: STRIP })).not.toBeInTheDocument();

  pushTask(task({ taskId: "t1", status: "running", description: "Fake build" }));
  pushTask(task({ taskId: "t2", status: "completed", description: "Fake lint" }));
  expect(screen.getByRole("button", { name: "1 task running" })).toBeInTheDocument();

  pushTask(task({ taskId: "t1", status: "completed", description: "Fake build" }));
  expect(screen.getByRole("button", { name: "2 tasks finished" })).toBeInTheDocument();
  expect(screen.queryByRole("button", { name: /running/ })).not.toBeInTheDocument();
});

test("strip_discloses_the_panel", async () => {
  mount("s-disclose");
  pushTask(task({ taskId: "t1", status: "running" }), "s-disclose");

  const strip = screen.getByRole("button", { name: "1 task running" });
  expect(strip).toHaveAttribute("aria-expanded", "false");
  expect(screen.queryByRole("list", { name: "Tasks" })).not.toBeInTheDocument();

  fireEvent.click(strip);
  const list = await screen.findByRole("list", { name: "Tasks" });
  expect(strip).toHaveAttribute("aria-expanded", "true");

  const controls = strip.getAttribute("aria-controls");
  expect(controls).toBeTruthy();
  const panel = document.getElementById(controls ?? "");
  expect(panel).not.toBeNull();
  expect(panel === list || panel?.contains(list)).toBe(true);
});

test("rows_show_status_kind_and_numbers", async () => {
  mount();
  pushTask(
    task({
      taskId: "t1",
      status: "running",
      description: "Fake review of the change",
      kind: "subagent",
      subagentType: "reviewer",
      toolUseId: "tu1",
      durationMs: 80_000,
      tokens: 12_345,
      toolUses: 4,
    }),
  );
  const list = await openPanel();
  const item = row(list, "Fake review of the change");
  expect(item).toHaveTextContent("Running");
  expect(item).toHaveTextContent("Subagent: reviewer");
  expect(item).toHaveTextContent("1 min 20 s");
  expect(item).toHaveTextContent("12.3k tokens");
  expect(item).toHaveTextContent("4 tool uses");
});

test("stop_and_background", async () => {
  mount();
  pushTask(task({ taskId: "t1", status: "running", description: "Fake build", toolUseId: "tu1" }));
  pushTask(
    task({
      taskId: "t2",
      status: "running",
      description: "Fake watcher",
      toolUseId: "tu2",
      backgrounded: true,
    }),
  );
  pushTask(
    task({ taskId: "t3", status: "completed", description: "Fake finished", toolUseId: "tu3" }),
  );
  const list = await openPanel();

  const first = row(list, "Fake build");
  const stop = within(first).getByRole("button", { name: "Stop" });
  expect(stop).toHaveAccessibleDescription(/Fake build/);
  fireEvent.click(stop);
  await waitFor(() => expect(mocks.agentStopTask).toHaveBeenCalledWith("s-1", "t1"));

  const move = within(first).getByRole("button", { name: "Move to background" });
  expect(move).toHaveAccessibleDescription(/Fake build/);
  fireEvent.click(move);
  await waitFor(() => expect(mocks.agentBackgroundTasks).toHaveBeenCalledWith("s-1", "tu1"));

  const backgrounded = row(list, "Fake watcher");
  expect(within(backgrounded).getByRole("button", { name: "Stop" })).toBeInTheDocument();
  expect(
    within(backgrounded).queryByRole("button", { name: "Move to background" }),
  ).not.toBeInTheDocument();

  const finished = row(list, "Fake finished");
  expect(
    within(finished).queryByRole("button", { name: "Move to background" }),
  ).not.toBeInTheDocument();
  expect(within(finished).queryByRole("button", { name: "Stop" })).not.toBeInTheDocument();
});

test("failures_are_said", async () => {
  mocks.agentStopTask = vi.fn().mockRejectedValue(new Error("fake failure"));
  mocks.agentBackgroundTasks = vi.fn().mockResolvedValue(false);
  mount();
  pushTask(task({ taskId: "t1", status: "running", description: "Fake build", toolUseId: "tu1" }));
  const list = await openPanel();
  const item = row(list, "Fake build");

  fireEvent.click(within(item).getByRole("button", { name: "Stop" }));
  const stopped = await screen.findByText("Could not stop the task.");
  expect(stopped.closest('[role="status"], [aria-live="polite"]')).not.toBeNull();

  fireEvent.click(within(item).getByRole("button", { name: "Move to background" }));
  const moved = await screen.findByText("Could not move it to the background.");
  expect(moved.closest('[role="status"], [aria-live="polite"]')).not.toBeNull();
});

test("clear_finished", async () => {
  mount();
  pushTask(task({ taskId: "t1", status: "running", description: "Fake build" }));
  pushTask(task({ taskId: "t2", status: "completed", description: "Fake lint" }));
  pushTask(task({ taskId: "t3", status: "failed", description: "Fake deploy" }));
  pushTask(task({ taskId: "t4", status: "pending", description: "Fake queue" }));
  const list = await openPanel();
  expect(within(list).getAllByRole("listitem")).toHaveLength(4);

  fireEvent.click(screen.getByRole("button", { name: "Clear finished" }));
  await waitFor(() => {
    const items = within(screen.getByRole("list", { name: "Tasks" })).getAllByRole("listitem");
    expect(items).toHaveLength(2);
  });
  const remaining = screen.getByRole("list", { name: "Tasks" });
  expect(remaining).toHaveTextContent("Fake build");
  expect(remaining).toHaveTextContent("Fake queue");
  expect(remaining).not.toHaveTextContent("Fake lint");
  expect(remaining).not.toHaveTextContent("Fake deploy");
});

test("long_summary_is_folded", async () => {
  const summary = Array.from({ length: 10 }, (_, i) => `Fake step ${i + 1} done`).join("\n");
  mount();
  pushTask(task({ taskId: "t1", status: "completed", description: "Fake build", summary }));
  const list = await openPanel();
  const item = row(list, "Fake build");

  for (let i = 1; i <= 4; i++) expect(item).toHaveTextContent(`Fake step ${i} done`);
  expect(item).not.toHaveTextContent("Fake step 5 done");
  const more = within(item).getByRole("button", { name: "Show more" });

  fireEvent.click(more);
  await waitFor(() => expect(row(list, "Fake build")).toHaveTextContent("Fake step 10 done"));
});

test("task_text_is_inert", async () => {
  mount();
  pushTask(task({ taskId: "t1", status: "running", description: "<img src=x>" }));
  const list = await openPanel();
  expect(within(list).getByText("<img src=x>")).toBeInTheDocument();
  expect(list.querySelector("img")).toBeNull();
});

test("panel_is_lazy", () => {
  const staticImport =
    /(?:^|\n)\s*(?:import(?!\s+type\b)|export)\b[^;]*?from\s*["'][^"']*tasks\/TasksPanel(?:\.tsx?|\.js)?["']|(?:^|\n)\s*import\s*["'][^"']*tasks\/TasksPanel(?:\.tsx?|\.js)?["']/;
  for (const file of ["ChatView.tsx", "TasksStrip.tsx"]) {
    const text = readFileSync(
      new URL(import.meta.url.replace(/tests\/tasks\/[^/]+$/, `src/chat/${file}`)),
      "utf8",
    );
    expect(text, file).not.toMatch(staticImport);
  }
});
