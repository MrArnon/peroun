import { expect, test } from "vitest";
import type { TaskInfo, TaskStatus } from "../../src/agent-types";
import { initialChatState, reduce } from "../../src/chat/reducer";

const task = (taskId: string, status: TaskStatus): TaskInfo => ({
  taskId,
  status,
  description: `Fake ${taskId}`,
  kind: "shell",
  subagentType: null,
  toolUseId: null,
  backgrounded: true,
  lastToolName: null,
  summary: null,
  tokens: null,
  toolUses: null,
  durationMs: null,
  typeWord: null,
  workflowName: null,
  ambient: false,
  parentTaskId: null,
});

test("a_closed_session_runs_no_tasks", () => {
  let state = initialChatState();
  for (const [id, status] of [
    ["t-run", "running"],
    ["t-wait", "pending"],
    ["t-done", "completed"],
  ] as const)
    state = reduce(state, { kind: "task", task: task(id, status) });
  state = reduce(state, { kind: "closed", reason: "fake reason" });

  expect(Object.keys(state.tasks ?? {})).toEqual(["t-done"]);
});
