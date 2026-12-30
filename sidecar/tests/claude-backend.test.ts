import { mkdtempSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { afterAll, afterEach, beforeEach, expect, test, vi } from "vitest";
import type { AgentSession } from "../src/backend.js";
import { createClaudeBackend } from "../src/claude/backend.js";
import type { AgentEvent, StartParams } from "../src/protocol.js";
import { isolatedAgentEnv } from "./helpers/isolated-env.js";

type Dict = Record<string, unknown>;

type Fake = {
  queryFn: (args: { prompt: AsyncIterable<unknown>; options: Dict }) => unknown;
  options: () => Dict;
  userMessages: Dict[];
  calls: string[];
  modes: string[];
  push: (m: unknown) => void;
  end: () => void;
  fail: (e: Error) => void;
};

const makeFake = (): Fake => {
  let options: Dict = {};
  const userMessages: Dict[] = [];
  const calls: string[] = [];
  const modes: string[] = [];
  const queue: unknown[] = [];
  let waiter: ((r: IteratorResult<unknown>) => void) | undefined;
  let rejecter: ((e: Error) => void) | undefined;
  let done = false;
  let failure: Error | undefined;

  const flush = () => {
    if (!waiter) return;
    if (failure) {
      const r = rejecter;
      waiter = undefined;
      rejecter = undefined;
      r?.(failure);
    } else if (queue.length > 0) {
      const w = waiter;
      waiter = undefined;
      rejecter = undefined;
      w({ value: queue.shift(), done: false });
    } else if (done) {
      const w = waiter;
      waiter = undefined;
      rejecter = undefined;
      w({ value: undefined, done: true });
    }
  };

  const queryFn = ({ prompt, options: o }: { prompt: AsyncIterable<unknown>; options: Dict }) => {
    options = o;
    void (async () => {
      for await (const m of prompt) userMessages.push(m as Dict);
    })().catch(() => {});
    return {
      [Symbol.asyncIterator]() {
        return {
          next: () =>
            new Promise<IteratorResult<unknown>>((resolve, reject) => {
              waiter = resolve;
              rejecter = reject;
              flush();
            }),
          return: async () => ({ value: undefined, done: true as const }),
        };
      },
      interrupt: async () => {
        calls.push("interrupt");
      },
      setPermissionMode: async (m: string) => {
        calls.push("setPermissionMode");
        modes.push(m);
      },
      close: () => {
        calls.push("close");
      },
    };
  };

  return {
    queryFn,
    options: () => options,
    userMessages,
    calls,
    modes,
    push: (m) => {
      queue.push(m);
      flush();
    },
    end: () => {
      done = true;
      flush();
    },
    fail: (e) => {
      failure = e;
      flush();
    },
  };
};

const agentRoot = mkdtempSync(join(tmpdir(), "peroun-backend-test-"));
afterAll(() => rmSync(agentRoot, { recursive: true, force: true }));

const baseParams: StartParams = {
  sessionKey: "k1",
  cwd: "/tmp/work",
  claudePath: "/opt/claude/bin/claude",
  env: isolatedAgentEnv(agentRoot),
};

let events: AgentEvent[];
let fake: Fake;

const begin = async (
  params: Partial<StartParams> = {},
): Promise<{ session: AgentSession; fake: Fake }> => {
  const backend = createClaudeBackend(fake.queryFn as never);
  const session = await backend.start({ ...baseParams, ...params }, (e) => events.push(e));
  return { session, fake };
};

const ofKind = <K extends AgentEvent["kind"]>(kind: K) =>
  events.filter((e): e is Extract<AgentEvent, { kind: K }> => e.kind === kind);

const canUse = (): ((
  tool: string,
  input: unknown,
  opts: { signal: AbortSignal; suggestions?: unknown[] },
) => Promise<Dict>) => fake.options().canUseTool as never;

beforeEach(() => {
  events = [];
  fake = makeFake();
});

afterEach(() => {
  fake.end();
});

test("options_use_installed_claude_and_all_setting_sources", async () => {
  await begin({ resumeId: "resume-9", settings: { theme: "dark" } });
  const o = fake.options();
  expect(o.pathToClaudeCodeExecutable).toBe("/opt/claude/bin/claude");
  expect(o.settingSources).toEqual(["user", "project", "local"]);
  expect(o.cwd).toBe("/tmp/work");
  expect(o.includePartialMessages).toBe(true);
  expect(o.resume).toBe("resume-9");
  expect(o.settings).toEqual({ theme: "dark" });
  expect(typeof o.canUseTool).toBe("function");

  const plain = makeFake();
  const backend = createClaudeBackend(plain.queryFn as never);
  await backend.start(baseParams, () => {});
  expect(plain.options()).not.toHaveProperty("resume");
  expect(plain.options()).not.toHaveProperty("settings");
});

test("permission_mode_only_when_given", async () => {
  await begin();
  expect(fake.options().permissionMode).toBeUndefined();

  const other = makeFake();
  const backend = createClaudeBackend(other.queryFn as never);
  await backend.start({ ...baseParams, permissionMode: "plan" }, () => {});
  expect(other.options().permissionMode).toBe("plan");
});

test("env_strips_nested_session_vars", async () => {
  const saved = { ...process.env };
  try {
    process.env.CLAUDECODE = "1";
    process.env.CLAUDE_CODE_ENTRYPOINT = "cli";
    process.env.CLAUDE_CONFIG_DIR = "/tmp/claude-config";
    process.env.PEROUN_TEST_INHERITED = "from-parent";
    process.env.PEROUN_TEST_OVERRIDDEN = "from-parent";
    await begin({
      env: { PEROUN_TEST_OVERRIDDEN: "from-params", PEROUN_TEST_EXTRA: "extra" },
    });
    const env = fake.options().env as Record<string, string | undefined>;
    expect(env).not.toHaveProperty("CLAUDECODE");
    expect(env).not.toHaveProperty("CLAUDE_CODE_ENTRYPOINT");
    expect(env.CLAUDE_CONFIG_DIR).toBe("/tmp/claude-config");
    expect(env.PEROUN_TEST_INHERITED).toBe("from-parent");
    expect(env.PEROUN_TEST_OVERRIDDEN).toBe("from-params");
    expect(env.PEROUN_TEST_EXTRA).toBe("extra");
  } finally {
    for (const k of Object.keys(process.env)) {
      if (!(k in saved)) delete process.env[k];
    }
    for (const [k, v] of Object.entries(saved)) process.env[k] = v;
  }
});

test("init_maps_to_ready", async () => {
  const { session } = await begin();
  fake.push({
    type: "system",
    subtype: "init",
    session_id: "sess-7",
    model: "model-x",
    cwd: "/tmp/work",
    permissionMode: "default",
    mcp_servers: [],
    slash_commands: ["compact"],
  });
  await vi.waitFor(() => expect(ofKind("ready")).toHaveLength(1));
  expect(ofKind("ready")[0]?.agentSessionId).toBe("sess-7");

  await session.prompt("hi");
  await vi.waitFor(() => expect(fake.userMessages).toHaveLength(1));
  const m = fake.userMessages[0] as { message: { content: unknown }; origin: { kind: string } };
  expect(m.message.content).toBe("hi");
  expect(m.origin.kind).toBe("human");
});

test("text_deltas_and_assistant_blocks", async () => {
  await begin();
  fake.push({ type: "stream_event", event: { type: "message_start", message: { id: "m-1" } } });
  fake.push({
    type: "stream_event",
    event: { type: "content_block_delta", index: 0, delta: { type: "text_delta", text: "Hi" } },
  });
  fake.push({
    type: "assistant",
    message: { id: "m-1", content: [{ type: "text", text: "Hi" }] },
  });
  fake.push({
    type: "result",
    subtype: "success",
    is_error: false,
    num_turns: 1,
    duration_ms: 10,
  });
  await vi.waitFor(() => expect(ofKind("turnEnd")).toHaveLength(1));
  expect(events.map((e) => e.kind)).toEqual(["textDelta", "assistantMessage", "turnEnd"]);
  expect(ofKind("textDelta")[0]).toEqual({
    kind: "textDelta",
    messageId: "m-1",
    text: "Hi",
    index: 0,
  });
});

test("tool_results_map_per_block", async () => {
  await begin();
  fake.push({
    type: "user",
    message: {
      content: [
        { type: "tool_result", tool_use_id: "a", content: "one" },
        { type: "tool_result", tool_use_id: "b", content: "two", is_error: true },
      ],
    },
  });
  await vi.waitFor(() => expect(ofKind("toolResult")).toHaveLength(2));
  expect(ofKind("toolResult").map((e) => [e.toolUseId, e.isError])).toEqual([
    ["a", false],
    ["b", true],
  ]);
});

test("blocked_prompt_maps_to_prompt_blocked", async () => {
  await begin();
  fake.push({
    type: "result",
    subtype: "success",
    is_error: false,
    num_turns: 0,
    duration_ms: 3,
    result: "UserPromptSubmit operation blocked by hook: not today",
  });
  await vi.waitFor(() => expect(ofKind("turnEnd")).toHaveLength(1));
  expect(ofKind("promptBlocked")).toEqual([{ kind: "promptBlocked", reason: "not today" }]);
  expect(events.map((e) => e.kind)).toEqual(["promptBlocked", "turnEnd"]);
});

test("unknown_message_maps_to_other", async () => {
  await begin();
  fake.push({ type: "system", subtype: "compact_boundary" });
  await vi.waitFor(() => expect(ofKind("other")).toHaveLength(1));
  expect(ofKind("other")[0]?.type).toBe("system/compact_boundary");
});

test("permission_allow_once_and_always_and_deny", async () => {
  const { session } = await begin();
  const signal = new AbortController().signal;
  const suggestions = [{ type: "addRules", behavior: "allow" }];

  const once = canUse()("Bash", { command: "ls" }, { signal });
  await vi.waitFor(() => expect(ofKind("permissionRequest")).toHaveLength(1));
  const first = ofKind("permissionRequest")[0];
  expect(first).toMatchObject({
    toolName: "Bash",
    input: { command: "ls" },
    canAllowAlways: false,
  });
  session.respond(first?.requestId ?? "", {
    kind: "permission",
    decision: "allowOnce",
  });
  expect(await once).toMatchObject({ behavior: "allow", updatedInput: { command: "ls" } });

  const always = canUse()("Bash", { command: "pwd" }, { signal, suggestions });
  await vi.waitFor(() => expect(ofKind("permissionRequest")).toHaveLength(2));
  const second = ofKind("permissionRequest")[1];
  expect(second?.canAllowAlways).toBe(true);
  session.respond(second?.requestId ?? "", { kind: "permission", decision: "allowAlways" });
  expect(await always).toMatchObject({ behavior: "allow", updatedPermissions: suggestions });

  const denied = canUse()("Bash", { command: "rm x" }, { signal });
  await vi.waitFor(() => expect(ofKind("permissionRequest")).toHaveLength(3));
  const third = ofKind("permissionRequest")[2];
  session.respond(third?.requestId ?? "", { kind: "permission", decision: "deny" });
  expect(await denied).toEqual({ behavior: "deny", message: "Denied by the user" });

  const custom = canUse()("Bash", { command: "rm y" }, { signal });
  await vi.waitFor(() => expect(ofKind("permissionRequest")).toHaveLength(4));
  const fourth = ofKind("permissionRequest")[3];
  session.respond(fourth?.requestId ?? "", {
    kind: "permission",
    decision: "deny",
    message: "too risky",
  });
  expect(await custom).toEqual({ behavior: "deny", message: "too risky" });

  const ids = ofKind("permissionRequest").map((e) => e.requestId);
  expect(new Set(ids).size).toBe(4);
});

test("question_answers_are_passed_back", async () => {
  const { session } = await begin();
  const input = {
    questions: [
      {
        question: "Which flavour?",
        header: "Flavour",
        multiSelect: false,
        options: [
          { label: "A", description: "first" },
          { label: "B", description: "second" },
        ],
      },
    ],
  };
  const pending = canUse()("AskUserQuestion", input, { signal: new AbortController().signal });
  await vi.waitFor(() => expect(ofKind("questionRequest")).toHaveLength(1));
  const req = ofKind("questionRequest")[0];
  expect(req?.questions).toEqual(input.questions);
  session.respond(req?.requestId ?? "", { kind: "question", answers: { "Which flavour?": "B" } });
  expect(await pending).toEqual({
    behavior: "allow",
    updatedInput: { ...input, answers: { "Which flavour?": "B" } },
  });
});

test("plan_approve_and_reject_with_feedback", async () => {
  const { session } = await begin();
  const signal = new AbortController().signal;

  const approved = canUse()("ExitPlanMode", { plan: "1. do it" }, { signal });
  await vi.waitFor(() => expect(ofKind("planRequest")).toHaveLength(1));
  const first = ofKind("planRequest")[0];
  expect(first?.plan).toBe("1. do it");
  session.respond(first?.requestId ?? "", { kind: "plan", approve: true });
  expect(await approved).toMatchObject({ behavior: "allow" });

  const rejected = canUse()("ExitPlanMode", { plan: "2. other" }, { signal });
  await vi.waitFor(() => expect(ofKind("planRequest")).toHaveLength(2));
  const second = ofKind("planRequest")[1];
  session.respond(second?.requestId ?? "", {
    kind: "plan",
    approve: false,
    feedback: "split step one",
  });
  expect(await rejected).toEqual({ behavior: "deny", message: "split step one" });

  const bare = canUse()("ExitPlanMode", { plan: "3. bare" }, { signal });
  await vi.waitFor(() => expect(ofKind("planRequest")).toHaveLength(3));
  const third = ofKind("planRequest")[2];
  session.respond(third?.requestId ?? "", { kind: "plan", approve: false });
  expect(await bare).toEqual({ behavior: "deny", message: "Plan rejected by the user" });
});

test("pending_request_cancelled_on_interrupt", async () => {
  const { session } = await begin();
  const pending = canUse()(
    "Bash",
    { command: "sleep 9" },
    { signal: new AbortController().signal },
  );
  await vi.waitFor(() => expect(ofKind("permissionRequest")).toHaveLength(1));
  const id = ofKind("permissionRequest")[0]?.requestId;

  await session.interrupt();

  expect(fake.calls).toContain("interrupt");
  expect(await pending).toMatchObject({ behavior: "deny" });
  expect(ofKind("requestCancelled")).toEqual([{ kind: "requestCancelled", requestId: id }]);
});

test("pending_request_cancelled_on_abort_signal", async () => {
  await begin();
  const controller = new AbortController();
  const pending = canUse()("Bash", { command: "sleep 9" }, { signal: controller.signal });
  await vi.waitFor(() => expect(ofKind("permissionRequest")).toHaveLength(1));
  const id = ofKind("permissionRequest")[0]?.requestId;

  controller.abort();

  expect(await pending).toMatchObject({ behavior: "deny" });
  await vi.waitFor(() => expect(ofKind("requestCancelled")).toHaveLength(1));
  expect(ofKind("requestCancelled")[0]?.requestId).toBe(id);
});

test("sdk_error_emits_error_then_closed", async () => {
  await begin();
  fake.fail(new Error("boom from sdk"));
  await vi.waitFor(() => expect(ofKind("closed")).toHaveLength(1));
  const kinds = events.map((e) => e.kind);
  expect(kinds.indexOf("error")).toBeGreaterThanOrEqual(0);
  expect(kinds.indexOf("error")).toBeLessThan(kinds.indexOf("closed"));
  expect(ofKind("error")[0]?.message).toContain("boom from sdk");
  expect(ofKind("closed")[0]?.reason).toContain("boom from sdk");
});
