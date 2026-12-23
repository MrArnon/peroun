import { expect, test, vi } from "vitest";
import { createClaudeBackend } from "../src/claude/backend.js";
import type { AgentEvent, StartParams } from "../src/protocol.js";

const rows = [
  { value: "big", displayName: "Big", description: "", supportedEffortLevels: ["low", "high"] },
  { value: "small", displayName: "Small", description: "" },
];

const fakeQuery = () => {
  const queue: unknown[] = [];
  const prompts: unknown[] = [];
  let listed = 0;
  let waiter: ((r: IteratorResult<unknown>) => void) | undefined;
  const flush = () => {
    if (waiter && queue.length > 0) {
      const w = waiter;
      waiter = undefined;
      w({ value: queue.shift(), done: false });
    }
  };
  const queryFn = ({ prompt }: { prompt: AsyncIterable<unknown> }) => {
    void (async () => {
      for await (const m of prompt) prompts.push(m);
    })();
    return {
      [Symbol.asyncIterator]: () => ({
        next: () =>
          new Promise<IteratorResult<unknown>>((resolve) => {
            waiter = resolve;
            flush();
          }),
      }),
      interrupt: async () => {},
      setPermissionMode: async () => {},
      supportedModels: async () => {
        listed++;
        return rows;
      },
      setModel: async () => {},
      applyFlagSettings: async () => {},
      close: () => {},
    };
  };
  return {
    queryFn,
    prompts,
    listed: () => listed,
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

const params: StartParams = { sessionKey: "k1", cwd: "/tmp/work", claudePath: "/x" };

const start = (fake: ReturnType<typeof fakeQuery>, events: AgentEvent[], p = params) =>
  createClaudeBackend(fake.queryFn as never, async () => "2.1.400").start(p, (e) => events.push(e));

const models = (events: AgentEvent[]) =>
  events.filter((e): e is Extract<AgentEvent, { kind: "models" }> => e.kind === "models");

test("models_are_offered_before_the_first_prompt", async () => {
  const events: AgentEvent[] = [];
  const fake = fakeQuery();
  await start(fake, events);
  await vi.waitFor(() => expect(models(events)).toHaveLength(1));
  expect(models(events)[0]).toMatchObject({ current: null, effort: null });
  expect(models(events)[0].models.map((m) => m.value)).toEqual(["big", "small"]);
  expect(events.some((e) => e.kind === "ready")).toBe(false);
  expect(fake.prompts).toEqual([]);
});

test("the_profile_default_is_current_until_the_agent_reports", async () => {
  const events: AgentEvent[] = [];
  const fake = fakeQuery();
  await start(fake, events, { ...params, settings: { model: "small" } });
  await vi.waitFor(() => expect(models(events)).toHaveLength(1));
  expect(models(events)[0]).toMatchObject({ current: "small" });

  fake.push(init("big", { effort: "high" }));
  await vi.waitFor(() =>
    expect(models(events).at(-1)).toMatchObject({ current: "big", effort: "high" }),
  );
});

test("the_first_ready_fills_in_current_and_effort_without_asking_again", async () => {
  const events: AgentEvent[] = [];
  const fake = fakeQuery();
  await start(fake, events);
  await vi.waitFor(() => expect(models(events)).toHaveLength(1));
  fake.push(init("big", { effort: "low" }));
  await vi.waitFor(() => expect(models(events)).toHaveLength(2));
  expect(models(events)[1]).toMatchObject({ current: "big", effort: "low" });
  fake.push(init("big", { effort: "low" }));
  await new Promise((r) => setTimeout(r, 10));
  expect(models(events)).toHaveLength(2);
  expect(fake.listed()).toBe(1);
});

test("a_model_chosen_before_the_first_prompt_is_current", async () => {
  const events: AgentEvent[] = [];
  const fake = fakeQuery();
  const session = await start(fake, events);
  await vi.waitFor(() => expect(models(events)).toHaveLength(1));
  await session.setModel?.("big");
  expect(models(events).at(-1)).toMatchObject({ current: "big" });
  expect(events.some((e) => e.kind === "ready")).toBe(false);
});
