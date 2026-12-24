import { expect, test, vi } from "vitest";
import { createClaudeBackend } from "../src/claude/backend.js";
import { createMapState, mapMessage } from "../src/claude/map.js";
import type { AgentEvent } from "../src/protocol.js";

type State = ReturnType<typeof createMapState>;
type ContextUsage = { kind: "contextUsage"; usedTokens: number; windowTokens: number | null };

const map = (m: unknown, state: State): AgentEvent[] => mapMessage(m as never, state);

const usageOf = (events: AgentEvent[]): ContextUsage[] =>
  (events as { kind: string }[]).filter((e) => e.kind === "contextUsage") as ContextUsage[];

const kinds = (events: AgentEvent[]): string[] => events.map((e) => e.kind);

const init = (model: string) => ({
  type: "system",
  subtype: "init",
  session_id: "sess-1",
  model,
  cwd: "/tmp/work",
  permissionMode: "default",
  mcp_servers: [],
  slash_commands: [],
});

const mainUsage = {
  input_tokens: 1000,
  cache_creation_input_tokens: 200,
  cache_read_input_tokens: 3000,
  output_tokens: 50,
};

const assistant = (usage: unknown, extra: object = {}, id = "msg-1") => ({
  type: "assistant",
  parent_tool_use_id: null,
  session_id: "sess-1",
  message: {
    id,
    role: "assistant",
    content: [{ type: "text", text: "Synthetic reply" }],
    ...(usage === undefined ? {} : { usage }),
  },
  ...extra,
});

const modelEntry = (inputTokens: number, contextWindow: number, extra: object = {}) => ({
  inputTokens,
  outputTokens: 10,
  cacheReadInputTokens: 0,
  cacheCreationInputTokens: 0,
  webSearchRequests: 0,
  costUSD: 0,
  contextWindow,
  ...extra,
});

const result = (modelUsage: Record<string, unknown>) => ({
  type: "result",
  subtype: "success",
  is_error: false,
  num_turns: 1,
  duration_ms: 10,
  result: "done",
  session_id: "sess-1",
  modelUsage,
});

const expectUsageRightBeforeTurnEnd = (events: AgentEvent[], expected: ContextUsage) => {
  const k = kinds(events);
  const end = k.indexOf("turnEnd");
  expect(end).toBeGreaterThan(0);
  expect(events[end - 1]).toEqual(expected);
  expect(usageOf(events)).toHaveLength(1);
};

test("usage_from_the_main_loop_message", () => {
  const state = createMapState();
  const events = map(assistant(mainUsage), state);
  const k = kinds(events);
  const at = k.indexOf("contextUsage");
  expect(at).toBeGreaterThan(0);
  expect(k[at - 1]).toBe("assistantMessage");
  expect(events.at(-1)).toEqual({ kind: "contextUsage", usedTokens: 4250, windowTokens: null });
  expect(usageOf(events)).toHaveLength(1);

  const absent = createMapState();
  const noParentField = { ...assistant(mainUsage) } as Record<string, unknown>;
  delete noParentField.parent_tool_use_id;
  expect(usageOf(map(noParentField, absent))).toEqual([
    { kind: "contextUsage", usedTokens: 4250, windowTokens: null },
  ]);

  const partial = createMapState();
  expect(
    usageOf(
      map(
        assistant({ input_tokens: "500", output_tokens: 7, cache_read_input_tokens: null }),
        partial,
      ),
    ),
  ).toEqual([{ kind: "contextUsage", usedTokens: 7, windowTokens: null }]);

  const sub = createMapState();
  expect(usageOf(map(assistant(mainUsage, { parent_tool_use_id: "tool-1" }), sub))).toEqual([]);
  expect(
    usageOf(map(result({ "m-a": modelEntry(1000, 200000) }), sub)),
    "a subagent's usage never makes the tokens in use known",
  ).toEqual([]);

  const mixed = createMapState();
  map(assistant(mainUsage), mixed);
  expect(
    usageOf(
      map(
        assistant(
          { input_tokens: 90000, output_tokens: 1 },
          { parent_tool_use_id: "tool-1" },
          "msg-sub",
        ),
        mixed,
      ),
    ),
  ).toEqual([]);
  expectUsageRightBeforeTurnEnd(map(result({ "m-a": modelEntry(1000, 200000) }), mixed), {
    kind: "contextUsage",
    usedTokens: 4250,
    windowTokens: 200000,
  });
});

test("window_from_the_current_model", () => {
  const state = createMapState();
  map(init("m-a"), state);
  map(assistant(mainUsage), state);
  const events = map(
    result({
      "m-small": modelEntry(90000, 100000, { cacheReadInputTokens: 50000 }),
      "m-a": modelEntry(4000, 200000),
    }),
    state,
  );
  expectUsageRightBeforeTurnEnd(events, {
    kind: "contextUsage",
    usedTokens: 4250,
    windowTokens: 200000,
  });

  const fallback = createMapState();
  map(init("m-a"), fallback);
  map(assistant(mainUsage), fallback);
  const picked = map(
    result({
      "m-x": modelEntry(1000, 100000),
      "m-y": modelEntry(500, 300000, { cacheReadInputTokens: 2000 }),
      "m-z": modelEntry(100, 400000, { cacheCreationInputTokens: 300 }),
    }),
    fallback,
  );
  expectUsageRightBeforeTurnEnd(picked, {
    kind: "contextUsage",
    usedTokens: 4250,
    windowTokens: 300000,
  });

  const unknownTokens = createMapState();
  map(init("m-a"), unknownTokens);
  const early = map(result({ "m-a": modelEntry(4000, 200000) }), unknownTokens);
  expect(kinds(early)).toContain("turnEnd");
  expect(usageOf(early)).toEqual([]);
});

test("bar_follows_compaction_and_model_change", async () => {
  const state = createMapState();
  map(init("m-a"), state);
  map(assistant(mainUsage), state);
  expect(usageOf(map(result({ "m-a": modelEntry(4000, 200000) }), state)).at(-1)).toEqual({
    kind: "contextUsage",
    usedTokens: 4250,
    windowTokens: 200000,
  });

  const compacted = map(
    {
      type: "system",
      subtype: "compact_boundary",
      session_id: "sess-1",
      compact_metadata: { trigger: "auto", pre_tokens: 150000, post_tokens: 9000 },
    },
    state,
  );
  expect(usageOf(compacted)).toEqual([
    { kind: "contextUsage", usedTokens: 9000, windowTokens: 200000 },
  ]);

  expect(
    usageOf(
      map(
        {
          type: "system",
          subtype: "compact_boundary",
          session_id: "sess-1",
          compact_metadata: { trigger: "manual", pre_tokens: 9000 },
        },
        state,
      ),
    ),
    "no post-compaction count, no event",
  ).toEqual([]);

  expect(usageOf(map(init("m-b"), state))).toEqual([
    { kind: "contextUsage", usedTokens: 9000, windowTokens: null },
  ]);

  const next = map(result({ "m-b": modelEntry(9000, 1000000) }), state);
  expectUsageRightBeforeTurnEnd(next, {
    kind: "contextUsage",
    usedTokens: 9000,
    windowTokens: 1000000,
  });

  expect(usageOf(map(init("m-b"), state)), "same model keeps the window").toEqual([]);

  const queue: unknown[] = [];
  let waiter: ((r: IteratorResult<unknown>) => void) | undefined;
  const flush = () => {
    if (waiter && queue.length > 0) {
      const w = waiter;
      waiter = undefined;
      w({ value: queue.shift(), done: false });
    }
  };
  const modelCalls: string[] = [];
  const queryFn = () => ({
    [Symbol.asyncIterator]: () => ({
      next: () =>
        new Promise<IteratorResult<unknown>>((resolve) => {
          waiter = resolve;
          flush();
        }),
      return: async () => ({ value: undefined, done: true as const }),
    }),
    interrupt: async () => {},
    setPermissionMode: async () => {},
    supportedModels: async () => [
      { value: "m-a", displayName: "Model A", description: "" },
      { value: "m-b", displayName: "Model B", description: "" },
    ],
    setModel: async (m: string) => {
      modelCalls.push(m);
    },
    applyFlagSettings: async () => {},
    close: () => {},
  });
  const push = (m: unknown) => {
    queue.push(m);
    flush();
  };
  const events: AgentEvent[] = [];
  const session = await createClaudeBackend(queryFn as never).start(
    { sessionKey: "k1", cwd: "/tmp/work", claudePath: "/x" },
    (e) => events.push(e),
  );
  push(init("m-a"));
  push(assistant(mainUsage));
  push(result({ "m-a": modelEntry(4000, 200000) }));
  await vi.waitFor(() =>
    expect(usageOf(events).at(-1)).toEqual({
      kind: "contextUsage",
      usedTokens: 4250,
      windowTokens: 200000,
    }),
  );
  const before = usageOf(events).length;
  await session.setModel?.("m-b");
  expect(modelCalls).toEqual(["m-b"]);
  await vi.waitFor(() => expect(usageOf(events)).toHaveLength(before + 1));
  expect(usageOf(events).at(-1)).toEqual({
    kind: "contextUsage",
    usedTokens: 4250,
    windowTokens: null,
  });
});

test("no_usage_no_event", () => {
  const state = createMapState();
  const bare = map(assistant(undefined), state);
  expect(kinds(bare)).toContain("assistantMessage");
  expect(usageOf(bare)).toEqual([]);

  expect(usageOf(map(assistant(null, {}, "msg-2"), state))).toEqual([]);

  const zeros = map(
    assistant(
      {
        input_tokens: 0,
        cache_creation_input_tokens: 0,
        cache_read_input_tokens: 0,
        output_tokens: 0,
      },
      {},
      "msg-3",
    ),
    state,
  );
  expect(kinds(zeros)).toContain("assistantMessage");
  expect(usageOf(zeros)).toEqual([]);

  expect(
    usageOf(map(result({ "m-a": modelEntry(4000, 200000) }), state)),
    "tokens in use still unknown",
  ).toEqual([]);
});
