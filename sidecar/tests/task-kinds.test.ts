import { readFileSync } from "node:fs";
import { expect, test } from "vitest";
import { createMapState, mapMessage } from "../src/claude/map.js";
import type { AgentEvent, TaskInfo } from "../src/protocol.js";

type Dict = Record<string, unknown>;
type Case = { toolCalls: { id: string; name: string }[]; frames: Dict[] };

const cases = JSON.parse(
  readFileSync(new URL("../../fixtures/release-1-0/task-frames.json", import.meta.url), "utf8"),
) as Record<string, Case>;

const map = (m: unknown, state: ReturnType<typeof createMapState>): AgentEvent[] =>
  mapMessage(m as never, state);

const toolCallsMessage = (calls: Case["toolCalls"]): Dict => ({
  type: "assistant",
  message: {
    id: "msg-fake-1",
    content: calls.map((c) => ({ type: "tool_use", id: c.id, name: c.name, input: {} })),
  },
});

function run(name: string, withCalls = true) {
  const c = cases[name];
  if (!c) throw new Error(`no fixture case ${name}`);
  const state = createMapState();
  if (withCalls && c.toolCalls.length > 0) map(toolCallsMessage(c.toolCalls), state);
  const tasks: TaskInfo[] = [];
  for (const frame of c.frames) {
    for (const e of map(frame, state)) {
      if (e.kind === "task") tasks.push((e as { task: TaskInfo }).task);
    }
  }
  return { state, tasks };
}

const started = (extra: Dict): Dict => ({
  type: "system",
  subtype: "task_started",
  task_id: "xfakefuture",
  description: "Fake future task",
  ...extra,
});

test("workflow_and_monitor_tasks_have_their_kind", () => {
  const workflow = run("workflow");
  expect(workflow.tasks.length).toBeGreaterThan(0);
  for (const t of workflow.tasks) {
    expect(t.kind).toBe("workflow");
    expect(t.workflowName).toBe("sample-flow");
  }
  expect(workflow.state.tasks.get("wznt01sn4")).toMatchObject({
    kind: "workflow",
    workflowName: "sample-flow",
  });

  const monitor = run("monitor");
  expect(monitor.tasks.length).toBeGreaterThan(0);
  for (const t of monitor.tasks) expect(t.kind).toBe("monitor");
  expect(monitor.state.tasks.get("bnc1ty31l")?.kind).toBe("monitor");

  const resumed = run("monitor", false);
  expect(resumed.state.tasks.get("bnc1ty31l")?.kind).toBe("shell");

  expect(run("bg-shell").state.tasks.get("bbcwvn7hy")?.kind).toBe("shell");
  expect(run("tool-server").state.tasks.get("msampletask")?.kind).toBe("monitor");
  expect(run("bg-subagent").state.tasks.get("aee0958f723857485")?.kind).toBe("subagent");
  expect(run("fg-subagent").state.tasks.get("a4b0b3457da6b43d1")?.kind).toBe("subagent");
  expect(run("foreground-registered").tasks.at(0)).toMatchObject({
    kind: "subagent",
    backgrounded: false,
  });
});

test("ambient_tasks_do_not_count", () => {
  const ambient = run("ambient");
  expect(ambient.state.tasks.get("bsampleamb")?.ambient).toBe(true);

  const skipped = createMapState();
  map(started({ task_id: "bfakeskip", task_type: "local_bash", skip_transcript: true }), skipped);
  expect(skipped.tasks.get("bfakeskip")?.ambient).toBe(true);

  const plain = run("bg-shell");
  expect(plain.state.tasks.get("bbcwvn7hy")?.ambient).toBe(false);

  const child = run("parent");
  expect(child.state.tasks.get("bsamplechild")?.parentTaskId).toBe("asampleparent0001");
  const bad = createMapState();
  map(started({ task_type: "local_bash", parent_task_id: "../not a task id" }), bad);
  expect(bad.tasks.get("xfakefuture")?.parentTaskId).toBeNull();
});

test("unknown_types_keep_their_word", () => {
  const state = createMapState();
  const events = map(started({ task_type: "future_kind" }), state);
  expect(events).toHaveLength(1);
  expect(events[0]?.kind).toBe("task");
  const task = (events[0] as { task: TaskInfo }).task;
  expect(task.kind).toBe("other");
  expect(task.typeWord).toBe("future_kind");
  expect(task.workflowName).toBeNull();

  const made = run("unknown-type").state.tasks.get("xsampleother");
  expect(made).toMatchObject({ kind: "other", typeWord: "sample_kind" });
});
