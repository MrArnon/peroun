import { expect, test, vi } from "vitest";
import { createClaudeBackend } from "../src/claude/backend.js";
import type { AgentEvent } from "../src/protocol.js";

const fakeQuery = (supportedModels: () => Promise<unknown[]>) => {
  const queue: unknown[] = [];
  let waiter: ((r: IteratorResult<unknown>) => void) | undefined;
  const flush = () => {
    if (waiter && queue.length > 0) {
      const w = waiter;
      waiter = undefined;
      w({ value: queue.shift(), done: false });
    }
  };
  const queryFn = () => ({
    [Symbol.asyncIterator]: () => ({
      next: () =>
        new Promise<IteratorResult<unknown>>((resolve) => {
          waiter = resolve;
          flush();
        }),
    }),
    interrupt: async () => {},
    setPermissionMode: async () => {},
    supportedModels,
    setModel: async () => {},
    applyFlagSettings: async () => {},
    close: () => {},
  });
  return {
    queryFn,
    push: (m: unknown) => {
      queue.push(m);
      flush();
    },
  };
};

const init = (model: string, extra: object = {}) => ({
  type: "system",
  subtype: "init",
  session_id: "sess-1",
  model,
  cwd: "/tmp/work",
  permissionMode: "default",
  mcp_servers: [],
  slash_commands: [],
  ...extra,
});

const rows = [
  {
    value: "big",
    resolvedModel: "big-test-2",
    displayName: "Big",
    description: "",
    supportedEffortLevels: ["low", "high"],
  },
  { value: "small", displayName: "Small", description: "" },
];

const start = async (fake: ReturnType<typeof fakeQuery>, events: AgentEvent[]) =>
  createClaudeBackend(fake.queryFn as never).start(
    { sessionKey: "k1", cwd: "/tmp/work", claudePath: "/x" },
    (e) => events.push(e),
  );

const models = (events: AgentEvent[]) =>
  events.filter((e): e is Extract<AgentEvent, { kind: "models" }> => e.kind === "models");

test("resolved_id_and_reported_effort_mark_the_alias_row", async () => {
  const events: AgentEvent[] = [];
  const fake = fakeQuery(async () => rows);
  await start(fake, events);
  fake.push(init("big-test-2", { effort: "high" }));
  await vi.waitFor(() =>
    expect(models(events).at(-1)).toMatchObject({ current: "big", effort: "high" }),
  );
  const listed = models(events).at(-1)?.models ?? [];
  expect(listed.find((m) => m.value === "big")?.resolvedModel).toBe("big-test-2");
  expect(listed.find((m) => m.value === "small")).not.toHaveProperty("resolvedModel");
});

test("changes_are_reported_back_and_effort_drops_where_unsupported", async () => {
  const events: AgentEvent[] = [];
  const fake = fakeQuery(async () => rows);
  const session = await start(fake, events);
  fake.push(init("big"));
  await vi.waitFor(() => expect(models(events).at(-1)).toMatchObject({ current: "big" }));
  await session.setEffort?.("low");
  expect(models(events).at(-1)).toMatchObject({ current: "big", effort: "low" });
  await session.setModel?.("small");
  expect(models(events).at(-1)).toMatchObject({ current: "small", effort: null });
  await expect(session.setEffort?.("huge")).rejects.toThrow(/not allowed/);
});

test("no_models_event_when_the_agent_cannot_list_them", async () => {
  const events: AgentEvent[] = [];
  const fake = fakeQuery(async () => {
    throw new Error("not available");
  });
  await start(fake, events);
  fake.push(init("big"));
  await vi.waitFor(() => expect(events.some((e) => e.kind === "ready")).toBe(true));
  await new Promise((r) => setTimeout(r, 10));
  expect(models(events)).toHaveLength(0);
});

test("later_init_frames_update_current_model_and_effort", async () => {
  const events: AgentEvent[] = [];
  const fake = fakeQuery(async () => rows);
  await start(fake, events);
  fake.push(init("big", { effort: "high" }));
  await vi.waitFor(() =>
    expect(models(events).at(-1)).toMatchObject({ current: "big", effort: "high" }),
  );
  const seen = models(events).length;
  fake.push(init("big", { effort: "high" }));
  fake.push(init("small", { effort: null }));
  await vi.waitFor(() => expect(models(events)).toHaveLength(seen + 1));
  expect(models(events).at(-1)).toMatchObject({ current: "small", effort: null });
});

test("a_model_set_before_the_list_arrives_wins", async () => {
  const events: AgentEvent[] = [];
  let release: (v: unknown[]) => void = () => {};
  const fake = fakeQuery(
    () =>
      new Promise<unknown[]>((resolve) => {
        release = resolve;
      }),
  );
  const session = await start(fake, events);
  fake.push(init("big"));
  await vi.waitFor(() => expect(events.some((e) => e.kind === "ready")).toBe(true));
  await session.setModel?.("small");
  release(rows);
  await vi.waitFor(() => expect(models(events)).toHaveLength(1));
  expect(models(events)[0]).toMatchObject({ current: "small" });
});
