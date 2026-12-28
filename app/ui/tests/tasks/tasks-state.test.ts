import { expect, test } from "vitest";
import type { AgentEvent, TaskInfo, TaskStatus } from "../../src/agent-types";
import { type ChatState, initialChatState, reduce } from "../../src/chat/reducer";
import { elapsed, kindLine, tokens, toolUses } from "../../src/chat/tasks/format";

type Action = Parameters<typeof reduce>[1];

function run(actions: Action[], from: ChatState = initialChatState()): ChatState {
  return actions.reduce<ChatState>((state, action) => reduce(state, action), from);
}

function task(overrides: Partial<TaskInfo> = {}): TaskInfo {
  return {
    taskId: "t1",
    status: "running",
    description: "Fake task",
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

const taskEvent = (t: TaskInfo): AgentEvent => ({ kind: "task", task: t });

test("task_events_merge_by_id", () => {
  const state = run([
    taskEvent(task({ taskId: "t1", status: "running", description: "Fake first" })),
    taskEvent(task({ taskId: "t2", status: "pending", description: "Fake second" })),
    taskEvent(
      task({ taskId: "t1", status: "completed", description: "Fake first", summary: "Done" }),
    ),
  ]);
  const tasks = state.tasks ?? {};
  expect(Object.keys(tasks).sort()).toEqual(["t1", "t2"]);
  expect(tasks.t1).toMatchObject({ taskId: "t1", status: "completed", summary: "Done" });
  expect(tasks.t2).toMatchObject({ taskId: "t2", status: "pending" });
});

test("clear_finished_keeps_active", () => {
  const statuses: TaskStatus[] = [
    "pending",
    "running",
    "paused",
    "completed",
    "failed",
    "stopped",
    "killed",
  ];
  const loaded = run(statuses.map((status) => taskEvent(task({ taskId: `t-${status}`, status }))));
  expect(Object.keys(loaded.tasks ?? {})).toHaveLength(7);

  const cleared = reduce(loaded, { kind: "clearFinishedTasks" });
  expect(Object.keys(cleared.tasks ?? {}).sort()).toEqual(["t-paused", "t-pending", "t-running"]);
});

test("format_helpers", () => {
  expect(elapsed(45_000)).toBe("45 s");
  expect(elapsed(80_000)).toBe("1 min 20 s");
  expect(elapsed(7_500_000)).toBe("2 h 5 min");

  expect(tokens(950)).toBe("950 tokens");
  expect(tokens(12_345)).toBe("12.3k tokens");

  expect(toolUses(1)).toBe("1 tool use");
  expect(toolUses(4)).toBe("4 tool uses");

  expect(kindLine(task({ kind: "shell" }))).toBe("Shell command");
  expect(kindLine(task({ kind: "subagent", subagentType: "reviewer" }))).toBe("Subagent: reviewer");
  expect(kindLine(task({ kind: "subagent", subagentType: null }))).toBe("Subagent");
  expect(kindLine(task({ kind: "other" }))).toBe("Task");
});
