import { act, cleanup, fireEvent, render, screen, within } from "@testing-library/react";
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

test("clear_finished_leaves_focus_in_the_message_box", async () => {
  mount();
  pushTask(task({ taskId: "t1", status: "running", description: "Fake build" }));
  pushTask(task({ taskId: "t2", status: "completed", description: "Fake lint" }));
  const list = await openPanel();
  expect(within(list).getAllByRole("listitem")).toHaveLength(2);

  const clear = screen.getByRole("button", { name: "Clear finished" });
  clear.focus();
  await act(async () => {
    fireEvent.click(clear);
  });
  expect(screen.queryByRole("button", { name: "Clear finished" })).toBeNull();
  expect(screen.getByRole("textbox", { name: "Message" })).toHaveFocus();
});
