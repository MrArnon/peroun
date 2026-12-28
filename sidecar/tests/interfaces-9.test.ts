import { expect, test } from "vitest";
import type { AgentBackend, AgentSession } from "../src/backend.js";
import { createMapState, mapMessage } from "../src/claude/map.js";
import type { AgentEvent, TaskInfo, TaskKind } from "../src/protocol.js";
import { createServer } from "../src/server.js";

type Msg = { id?: number; result?: unknown; error?: { code: number; message: string } };
type Answer = { queued: boolean } | undefined;

const open = (answer: () => Answer) => {
  const asked: string[] = [];
  const session = {
    prompt: async () => {},
    interrupt: async () => {},
    setMode: async (mode: string) => {
      asked.push(`mode ${mode}`);
      return answer();
    },
    setModel: async (model: string) => {
      asked.push(`model ${model}`);
      return answer();
    },
    setEffort: async (level: string) => {
      asked.push(`effort ${level}`);
      return answer();
    },
    respond: () => {},
    close: async () => {},
  } as unknown as AgentSession;
  const backend: AgentBackend = { start: async () => session };
  const lines: string[] = [];
  const server = createServer(backend, (l) => lines.push(l));
  let next = 1;
  const call = async (method: string, params: unknown): Promise<Msg> => {
    const id = next++;
    await server.handle(JSON.stringify({ jsonrpc: "2.0", id, method, params }));
    const found = lines.map((l) => JSON.parse(l) as Msg).find((m) => m.id === id);
    if (!found) throw new Error(`no reply for ${method}`);
    return found;
  };
  return { call, asked };
};

const START = { sessionKey: "k1", cwd: "/tmp/fake-work", claudePath: "/opt/fake/claude" };

test("set_option_answers_pass_through", async () => {
  for (const [answer, queued] of [
    [{ queued: true }, true],
    [{ queued: false }, false],
    [undefined, false],
  ] as const) {
    const { call, asked } = open(() => answer);
    expect((await call("session/start", START)).error).toBeUndefined();
    const mode = await call("session/setMode", { sessionKey: "k1", mode: "plan" });
    expect(mode.error).toBeUndefined();
    expect(mode.result, `setMode answering ${JSON.stringify(answer)}`).toEqual({ queued });
    const model = await call("session/setModel", { sessionKey: "k1", model: "fake-model" });
    expect(model.result).toEqual({ queued });
    const effort = await call("session/setEffort", { sessionKey: "k1", level: "high" });
    expect(effort.result).toEqual({ queued });
    expect(asked).toEqual(["mode plan", "model fake-model", "effort high"]);
  }
});

test("task_info_defaults", () => {
  const state = createMapState();
  const frame = {
    type: "system",
    subtype: "task_started",
    task_id: "tfake-defaults",
    description: "Fake task with nothing more",
    uuid: "00000000-0000-4000-8000-00000000fa11",
    session_id: "00000000-0000-4000-8000-000000000000",
  };
  const events = mapMessage(frame as never, state) as AgentEvent[];
  const task = events.find((e) => e.kind === "task") as { task: TaskInfo } | undefined;
  expect(task, JSON.stringify(events)).toBeDefined();
  const info = task?.task as TaskInfo;
  expect(info.taskId).toBe("tfake-defaults");
  expect(info).toMatchObject({
    typeWord: null,
    workflowName: null,
    ambient: false,
    parentTaskId: null,
  });
  expect(state.tasks.get("tfake-defaults")).toMatchObject({
    typeWord: null,
    workflowName: null,
    ambient: false,
    parentTaskId: null,
  });
  const kinds: TaskKind[] = ["shell", "subagent", "workflow", "monitor", "other"];
  expect(kinds).toContain(info.kind);
  const queued: AgentEvent = { kind: "optionsQueued", mode: "plan", model: "fake-model" };
  const returned: AgentEvent = { kind: "promptsReturned", prompts: [{ text: "fake held" }] };
  expect([queued.kind, returned.kind]).toEqual(["optionsQueued", "promptsReturned"]);
});
