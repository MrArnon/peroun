import { readFileSync } from "node:fs";
import { afterEach, expect, test, vi } from "vitest";
import { createClaudeBackend } from "../src/claude/backend.js";
import { createMapState, mapMessage } from "../src/claude/map.js";
import { applyTaskFrame, isTaskId, MAX_TASKS } from "../src/claude/tasks.js";
import { cleanLine } from "../src/clean.js";
import type { AgentEvent, TaskInfo } from "../src/protocol.js";
import { createServer } from "../src/server.js";

type Dict = Record<string, unknown>;
type Msg = { id?: number; result?: unknown; error?: { code: number; message: string } };
type SdkMethods = Partial<{
  stopTask: (taskId: string) => Promise<void>;
  backgroundTasks: (toolUseId?: string) => Promise<boolean>;
}>;

const fixture = (name: string): Dict =>
  JSON.parse(
    readFileSync(new URL(`../../fixtures/sdk/tasks/${name}.json`, import.meta.url), "utf8"),
  ) as Dict;

const map = (m: unknown, state: ReturnType<typeof createMapState>): AgentEvent[] =>
  mapMessage(m as never, state);

const fresh = {
  subagentType: null,
  lastToolName: null,
  summary: null,
  tokens: null,
  toolUses: null,
  durationMs: null,
  typeWord: null,
  workflowName: null,
  ambient: false,
  parentTaskId: null,
};

const taskEvent = (task: TaskInfo): AgentEvent[] => [{ kind: "task", task } as AgentEvent];

const shellBackground: TaskInfo = {
  ...fresh,
  taskId: "bfix00001",
  status: "running",
  description: "Run sleep 30",
  kind: "shell",
  toolUseId: "toolu_fixture_0001",
  backgrounded: true,
};

const shellForeground: TaskInfo = {
  ...fresh,
  taskId: "bfix00002",
  status: "running",
  description: "Run sleep 20",
  kind: "shell",
  toolUseId: "toolu_fixture_0002",
  backgrounded: false,
};

const subagent: TaskInfo = {
  ...fresh,
  taskId: "afix000000000001",
  status: "running",
  description: "Review the notes",
  kind: "subagent",
  subagentType: "general-purpose",
  toolUseId: "toolu_fixture_0004",
  backgrounded: false,
};

const started = (taskId: string, extra: Dict = {}): Dict => ({
  type: "system",
  subtype: "task_started",
  task_id: taskId,
  description: `Fake task ${taskId}`,
  task_type: "local_bash",
  ...extra,
});

test("started_frame_becomes_a_running_task", () => {
  const state = createMapState();
  const events = map(fixture("shell-background-started"), state);
  expect(events).toEqual(taskEvent(shellBackground));
  expect(events.some((e) => e.kind === "other")).toBe(false);
  expect(state.tasks.get("bfix00001")).toEqual(shellBackground);

  expect(map(fixture("shell-foreground-started"), createMapState())).toEqual(
    taskEvent(shellForeground),
  );

  const changed = fixture("background-tasks-changed");
  expect(applyTaskFrame(new Map(), changed)).toBeNull();
  expect(map(changed, state)).toEqual([{ kind: "other", type: "system/background_tasks_changed" }]);
  expect(state.tasks.size).toBe(1);
});

test("subagent_is_told_apart", () => {
  const state = createMapState();
  expect(map(fixture("subagent-foreground-started"), state)).toEqual(taskEvent(subagent));

  const progressed = { ...subagent, lastToolName: "Bash", tokens: 22, toolUses: 1, durationMs: 75 };
  expect(map(fixture("subagent-progress"), state)).toEqual(taskEvent(progressed));
  const moved = { ...progressed, backgrounded: true };
  expect(map(fixture("subagent-moved-to-background"), state)).toEqual(taskEvent(moved));

  expect(map(fixture("subagent-nested-shell-started"), state)).toEqual(
    taskEvent({
      ...fresh,
      taskId: "bfix00004",
      status: "running",
      description: "List the notes folder",
      kind: "shell",
      toolUseId: "toolu_fixture_0005",
      backgrounded: false,
      parentTaskId: "afix000000000001",
    }),
  );

  const done = { ...moved, status: "completed" as const };
  expect(map(fixture("subagent-completed-update"), state)).toEqual(taskEvent(done));
  expect(map(fixture("subagent-completed"), state)).toEqual(
    taskEvent({
      ...done,
      summary: "The notes hold one line.",
      tokens: 15,
      toolUses: 1,
      durationMs: 12122,
    }),
  );

  expect(map(fixture("subagent-background-started"), state)).toEqual(
    taskEvent({
      ...fresh,
      taskId: "afix000000000002",
      status: "running",
      description: "Check the readme",
      kind: "subagent",
      subagentType: "general-purpose",
      toolUseId: "toolu_fixture_0006",
      backgrounded: true,
    }),
  );

  const byType = map(
    started("tfake-type", { task_type: undefined, subagent_type: "fake-kind" }),
    state,
  );
  expect(byType).toEqual(
    taskEvent({
      ...fresh,
      taskId: "tfake-type",
      status: "running",
      description: "Fake task tfake-type",
      kind: "subagent",
      subagentType: "fake-kind",
      toolUseId: null,
      backgrounded: false,
    }),
  );
  const other = map(started("tfake-other", { task_type: "fake_type" }), state);
  expect(other).toEqual(
    taskEvent({
      ...fresh,
      taskId: "tfake-other",
      status: "running",
      description: "Fake task tfake-other",
      kind: "other",
      toolUseId: null,
      backgrounded: false,
      typeWord: "fake_type",
    }),
  );
});

test("progress_and_notification_merge", () => {
  const state = createMapState();
  const events = [
    ...map(fixture("subagent-foreground-started"), state),
    ...map(fixture("subagent-progress"), state),
    ...map(fixture("subagent-completed"), state),
  ];
  expect(events).toHaveLength(3);
  expect(events.every((e) => e.kind === "task")).toBe(true);
  expect(events[1]).toEqual({
    kind: "task",
    task: { ...subagent, lastToolName: "Bash", tokens: 22, toolUses: 1, durationMs: 75 },
  });
  expect(events[2]).toEqual({
    kind: "task",
    task: {
      ...subagent,
      status: "completed",
      lastToolName: "Bash",
      summary: "The notes hold one line.",
      tokens: 15,
      toolUses: 1,
      durationMs: 12122,
    },
  });

  const shell = createMapState();
  map(fixture("shell-background-started"), shell);
  expect(map(fixture("shell-background-stopped"), shell)).toEqual(
    taskEvent({ ...shellBackground, status: "stopped", summary: "Run sleep 30", durationMs: 2046 }),
  );
});

const updated = (taskId: string, patch: Dict): Dict => ({
  type: "system",
  subtype: "task_updated",
  task_id: taskId,
  patch,
});

test("updated_patch_applies", () => {
  const state = createMapState();
  map(fixture("shell-foreground-started"), state);
  const killed = { ...shellForeground, status: "killed" as const, backgrounded: true };
  expect(map(updated("bfix00002", { status: "killed", is_backgrounded: true }), state)).toEqual(
    taskEvent(killed),
  );
  expect(map(updated("bfix00002", { status: "fake-status" }), state)).toEqual(taskEvent(killed));
  expect(state.tasks.get("bfix00002")?.status).toBe("killed");

  const moved = createMapState();
  map(fixture("shell-foreground-started"), moved);
  const background = { ...shellForeground, backgrounded: true };
  expect(map(fixture("shell-moved-to-background"), moved)).toEqual(taskEvent(background));
  const finished = { ...background, status: "completed" as const };
  expect(map(fixture("shell-moved-completed-update"), moved)).toEqual(taskEvent(finished));
  expect(map(fixture("shell-moved-completed"), moved)).toEqual(
    taskEvent({
      ...finished,
      summary: 'Background command "Run sleep 20" completed (exit code 0)',
      durationMs: 20041,
    }),
  );

  const stopped = createMapState();
  map(fixture("shell-background-started"), stopped);
  expect(map(fixture("shell-background-killed"), stopped)).toEqual(
    taskEvent({ ...shellBackground, status: "killed" }),
  );
});

test("unknown_task_starts_a_record", () => {
  const state = createMapState();
  const events = map(
    {
      type: "system",
      subtype: "task_progress",
      task_id: "tfake-0001",
      description: "Running a fake step",
      last_tool_name: "FakeTool",
      usage: { total_tokens: 7, tool_uses: 2, duration_ms: 30 },
    },
    state,
  );
  expect(events).toEqual(
    taskEvent({
      ...fresh,
      taskId: "tfake-0001",
      status: "running",
      description: "",
      kind: "other",
      toolUseId: null,
      backgrounded: false,
      lastToolName: "FakeTool",
      tokens: 7,
      toolUses: 2,
      durationMs: 30,
    }),
  );

  expect(map(fixture("shell-foreground-completed"), state)).toEqual(
    taskEvent({
      ...fresh,
      taskId: "bfix00003",
      status: "completed",
      description: "",
      kind: "other",
      toolUseId: "toolu_fixture_0003",
      backgrounded: false,
      summary: "Run sleep 20",
      durationMs: 20043,
    }),
  );
  expect(state.tasks.size).toBe(2);
});

test("task_text_is_cleaned_and_bounded", () => {
  const state = createMapState();
  const rawDescription = `\u001b[31mRun\u202e fake ${"d".repeat(5000)}\u001b[0m`;
  const rawSubagent = `\u001b[1mfake-${"g".repeat(300)}\u001b[0m`;
  const rawTool = `\u202eFake${"x".repeat(300)}`;
  const rawSummary = `\u001b[2Kdone\u202e ${"s".repeat(10_000)}`;
  map(
    started("tfake-text", {
      task_type: "local_agent",
      subagent_type: rawSubagent,
      description: rawDescription,
    }),
    state,
  );
  map(
    {
      type: "system",
      subtype: "task_progress",
      task_id: "tfake-text",
      description: "Running a fake step",
      last_tool_name: rawTool,
    },
    state,
  );
  const events = map(
    {
      type: "system",
      subtype: "task_notification",
      task_id: "tfake-text",
      status: "completed",
      summary: rawSummary,
    },
    state,
  );
  const task = (events[0] as { task: TaskInfo }).task;
  expect(task.description).toBe(cleanLine(rawDescription, 200));
  expect(task.summary).toBe(cleanLine(rawSummary, 2000));
  expect(task.subagentType).toBe(cleanLine(rawSubagent, 100));
  expect(task.lastToolName).toBe(cleanLine(rawTool, 100));
  expect(task.description.startsWith("Run fake d")).toBe(true);
  const bytes = (s: string | null) => Buffer.byteLength(s ?? "", "utf8");
  // cleanLine may add an ellipsis after the cut.
  expect(bytes(task.description)).toBeLessThanOrEqual(203);
  expect(bytes(task.description)).toBeGreaterThan(150);
  expect(bytes(task.summary)).toBeLessThanOrEqual(2003);
  expect(bytes(task.summary)).toBeGreaterThan(1900);
  expect(bytes(task.subagentType)).toBeLessThanOrEqual(103);
  expect(bytes(task.lastToolName)).toBeLessThanOrEqual(103);
  for (const text of [task.description, task.summary, task.subagentType, task.lastToolName]) {
    expect(text).not.toContain("\u001b");
    expect(text).not.toContain("\u202e");
  }
  expect(JSON.stringify(state.tasks.get("tfake-text"))).toBe(JSON.stringify(task));
});

test("oldest_finished_task_goes_first", () => {
  expect(MAX_TASKS).toBe(200);
  const state = createMapState();
  const id = (i: number) => `tfake-${String(i).padStart(3, "0")}`;
  const complete = (i: number) =>
    map(
      { type: "system", subtype: "task_notification", task_id: id(i), status: "completed" },
      state,
    );
  map(started(id(0)), state);
  complete(0);
  for (let i = 1; i <= 5; i++) map(started(id(i)), state);
  complete(5);
  for (let i = 6; i < 200; i++) map(started(id(i)), state);
  expect(state.tasks.size).toBe(200);

  const last = map(started(id(200)), state);
  expect(last).toHaveLength(1);
  expect(last[0]?.kind).toBe("task");
  expect(state.tasks.size).toBe(200);
  expect(state.tasks.has(id(0))).toBe(false);
  expect(state.tasks.get(id(5))?.status).toBe("completed");
  for (let i = 1; i <= 200; i++) {
    if (i !== 5) expect(state.tasks.get(id(i))?.status).toBe("running");
  }
});

const ends: (() => void)[] = [];

afterEach(() => {
  for (const end of ends.splice(0)) end();
});

const makeQuery = (methods: SdkMethods) => {
  let waiter: ((r: IteratorResult<unknown>) => void) | undefined;
  let done = false;
  ends.push(() => {
    done = true;
    const w = waiter;
    waiter = undefined;
    w?.({ value: undefined, done: true });
  });
  return ({ prompt }: { prompt: AsyncIterable<unknown>; options: Dict }) => {
    void (async () => {
      for await (const _ of prompt) {
        // drain
      }
    })().catch(() => {});
    return {
      [Symbol.asyncIterator]() {
        return {
          next: () =>
            new Promise<IteratorResult<unknown>>((resolve) => {
              if (done) resolve({ value: undefined, done: true });
              else waiter = resolve;
            }),
          return: async () => ({ value: undefined, done: true as const }),
        };
      },
      interrupt: async () => {},
      setPermissionMode: async () => {},
      close: () => {},
      ...methods,
    };
  };
};

const open = async (methods: SdkMethods) => {
  const lines: string[] = [];
  const server = createServer(createClaudeBackend(makeQuery(methods) as never), (l) =>
    lines.push(l),
  );
  let next = 1;
  const call = async (method: string, params: Dict): Promise<Msg> => {
    const id = next++;
    await server.handle(JSON.stringify({ jsonrpc: "2.0", id, method, params }));
    return vi.waitFor(() => {
      const found = lines.map((l) => JSON.parse(l) as Msg).find((m) => m.id === id);
      if (!found) throw new Error(`no reply for ${id}`);
      return found;
    });
  };
  const opened = await call("session/start", {
    sessionKey: "k1",
    cwd: "/tmp/work",
    claudePath: "/opt/agent/bin/agent",
  });
  expect(opened.error).toBeUndefined();
  return { call, lines };
};

test("stop_and_background_are_passed_on", async () => {
  const stopped: string[] = [];
  const moved: (string | undefined)[] = [];
  const { call } = await open({
    stopTask: async (taskId) => {
      stopped.push(taskId);
    },
    backgroundTasks: async (...args: (string | undefined)[]) => {
      moved.push(args[0]);
      return args[0] === undefined;
    },
  });
  const stop = await call("session/stopTask", { sessionKey: "k1", taskId: "t1" });
  expect(stop.error).toBeUndefined();
  expect(stop.result).toEqual({});
  expect(stopped).toEqual(["t1"]);

  const withId = await call("session/backgroundTasks", {
    sessionKey: "k1",
    toolUseId: "toolu_fake_0001",
  });
  expect(withId.error).toBeUndefined();
  expect(withId.result).toEqual({ moved: false });
  // Without an id the agent would move every foreground task.
  for (const toolUseId of [undefined, null, "", "t\n1"]) {
    const without = await call("session/backgroundTasks", { sessionKey: "k1", toolUseId });
    expect(without.result).toBeUndefined();
    expect(without.error?.code).toBe(-32602);
  }
  expect(moved).toEqual(["toolu_fake_0001"]);
});

test("task_params_are_checked", async () => {
  const stopped: string[] = [];
  const { call } = await open({
    stopTask: async (taskId) => {
      stopped.push(taskId);
    },
  });
  for (const taskId of ["", "t".repeat(201), "t1\nt2", "t1\u0007", 5, null]) {
    const reply = await call("session/stopTask", { sessionKey: "k1", taskId });
    expect(reply.result).toBeUndefined();
    expect(reply.error?.code).toBe(-32602);
  }
  expect((await call("session/stopTask", { sessionKey: "k1" })).error?.code).toBe(-32602);
  expect(stopped).toEqual([]);

  const longest = "t".repeat(200);
  expect((await call("session/stopTask", { sessionKey: "k1", taskId: longest })).result).toEqual(
    {},
  );
  expect(stopped).toEqual([longest]);

  expect(isTaskId("t1")).toBe(true);
  expect(isTaskId(longest)).toBe(true);
  for (const bad of ["", "t".repeat(201), "t1\nt2", "t1\rt2", "\u001bt1", 5, null, undefined]) {
    expect(isTaskId(bad)).toBe(false);
  }
});

test("task_errors_hide_sdk_text", async () => {
  const { call, lines } = await open({
    stopTask: async () => {
      throw new Error("refused fake-token-1234");
    },
    backgroundTasks: async () => {
      throw new Error("refused https://u:p@h.invalid/?k=fake-token-1234");
    },
  });
  const stop = await call("session/stopTask", { sessionKey: "k1", taskId: "t1" });
  expect(stop.result).toBeUndefined();
  expect(stop.error?.code).toBe(-32000);
  expect(stop.error?.message).toBe("Could not stop the task");
  for (const params of [{ sessionKey: "k1", toolUseId: "toolu_fake_0001" }]) {
    const reply = await call("session/backgroundTasks", params);
    expect(reply.result).toBeUndefined();
    expect(reply.error?.code).toBe(-32000);
    expect(reply.error?.message).toBe("Could not move the work to the background");
  }
  expect(lines.join("\n")).not.toContain("fake-token");
  expect(lines.join("\n")).not.toContain("u:p@");

  const bare = await open({});
  const missingStop = await bare.call("session/stopTask", { sessionKey: "k1", taskId: "t1" });
  expect(missingStop.result).toBeUndefined();
  expect(missingStop.error?.code).toBe(-32601);
  const missingMove = await bare.call("session/backgroundTasks", {
    sessionKey: "k1",
    toolUseId: "toolu_fake_0001",
  });
  expect(missingMove.result).toBeUndefined();
  expect(missingMove.error?.code).toBe(-32601);
});

test("task_ids_pass_unchanged_or_not_at_all", () => {
  const tasks = new Map<string, TaskInfo>();
  const started = (task_id: unknown, tool_use_id: unknown) =>
    applyTaskFrame(tasks, {
      type: "system",
      subtype: "task_started",
      task_id,
      tool_use_id,
      description: "fake",
      task_type: "local_bash",
    });
  const spaced = "toolu  fake\u202e0001";
  expect(started("tfake-a", spaced)?.toolUseId).toBe(spaced);
  expect(started("tfake-b", "t".repeat(201))?.toolUseId).toBeNull();
  expect(started("tfake-c", "toolu\u0007fake")?.toolUseId).toBeNull();
  expect(started("t".repeat(201), "toolu_fake_0002")).toBeNull();
  expect(started("tfake\nd", "toolu_fake_0003")).toBeNull();
  expect(started("t".repeat(200), "toolu_fake_0004")?.taskId).toBe("t".repeat(200));
});
