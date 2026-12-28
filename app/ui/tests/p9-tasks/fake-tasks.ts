import { act, screen, within } from "@testing-library/react";
import { vi } from "vitest";
import type { AgentEvent, TaskInfo } from "../../src/agent-types";
import { listeners } from "../workspace/helpers";

export const CHIP = /^(Subagent|Shell|Workflow|Monitor|Task): /;
export const FINISHED = /^\d+ finished$/;

export function task(overrides: Partial<TaskInfo> = {}): TaskInfo {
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
  } as TaskInfo;
}

export function push(event: AgentEvent, key = "s-1") {
  act(() => {
    listeners.agentEvent?.({ sessionKey: key, event });
  });
}

export const pushTask = (t: TaskInfo, key = "s-1") => push({ kind: "task", task: t }, key);

export function pushReady(key = "s-1") {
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

export const chips = () => screen.queryAllByRole("button", { name: CHIP });

export function row(list: HTMLElement, description: string): HTMLElement {
  const item = within(list)
    .getAllByRole("listitem")
    .find((li) => li.textContent?.includes(description));
  if (!item) throw new Error(`no row for ${description}`);
  return item;
}

export function stubWindow() {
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
  const scroll = vi.fn();
  Object.defineProperty(Element.prototype, "scrollIntoView", {
    configurable: true,
    writable: true,
    value: scroll,
  });
  return scroll;
}
