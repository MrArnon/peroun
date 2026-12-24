import { expect, test, vi } from "vitest";
import { createClaudeBackend, startEnvValue } from "../src/claude/backend.js";
import { modelOverride, type ReadSettings, type SettingsSnapshot } from "../src/claude/settings.js";
import type { AgentEvent, StartParams } from "../src/protocol.js";

type Dict = Record<string, unknown>;

const rows = [
  {
    value: "default",
    displayName: "Default",
    description: "",
    resolvedModel: "m-big-1",
    supportedEffortLevels: ["low", "medium", "high", "max"],
  },
  {
    value: "big",
    displayName: "Big",
    description: "",
    resolvedModel: "m-big-1",
    supportedEffortLevels: ["low", "medium", "high", "max"],
  },
  {
    value: "small",
    displayName: "Small",
    description: "",
    resolvedModel: "m-small-1",
    supportedEffortLevels: ["low", "high"],
  },
];

const init = (model: string, effort?: string) => ({
  type: "system",
  subtype: "init",
  session_id: "s",
  model,
  cwd: "/tmp/work",
  permissionMode: "default",
  mcp_servers: [],
  slash_commands: [],
  ...(effort ? { effort } : {}),
});

const fakeQuery = (over: Dict = {}) => {
  const flags: unknown[] = [];
  const queue: unknown[] = [];
  let waiter: ((r: IteratorResult<unknown>) => void) | undefined;
  const push = (m: unknown) => {
    if (waiter) {
      const w = waiter;
      waiter = undefined;
      w({ value: m, done: false });
    } else queue.push(m);
  };
  const queryFn = () => ({
    [Symbol.asyncIterator]: () => ({
      next: () =>
        new Promise<IteratorResult<unknown>>((resolve) => {
          if (queue.length > 0) resolve({ value: queue.shift(), done: false });
          else waiter = resolve;
        }),
    }),
    interrupt: async () => {},
    setPermissionMode: async () => {},
    supportedModels: async () => rows,
    setModel: async () => {},
    applyFlagSettings: async (s: unknown) => {
      flags.push(s);
    },
    close: () => {},
    ...over,
  });
  return { queryFn, flags, push };
};

const params: StartParams = { sessionKey: "k1", cwd: "/tmp/work", claudePath: "/x" };

const snapshot = (s: Partial<SettingsSnapshot> = {}): ReadSettings =>
  vi.fn(async () => ({ model: null, effort: null, mode: null, ...s }));

const settle = () => new Promise((r) => setTimeout(r, 20));

const latest = (events: AgentEvent[]) =>
  events.filter((e) => e.kind === "models").at(-1) as
    | Extract<AgentEvent, { kind: "models" }>
    | undefined;

const open = async (
  read: ReadSettings,
  env: NodeJS.ProcessEnv = {},
  over: Dict = {},
  p: Partial<StartParams> = {},
  platform = "darwin",
) => {
  const fake = fakeQuery(over);
  const events: AgentEvent[] = [];
  const session = await createClaudeBackend(
    fake.queryFn as never,
    async () => "2.1.400",
    read,
    env,
    platform,
  ).start({ ...params, ...p }, (e) => events.push(e));
  await settle();
  return { events, session, fake };
};

test("a_chosen_level_comes_back_on_a_model_that_offers_it", async () => {
  const { events, session, fake } = await open(snapshot());
  await session.setModel?.("big");
  await session.setEffort?.("max");
  expect(latest(events)).toMatchObject({ current: "big", effort: "max" });
  await session.setModel?.("small");
  expect(latest(events)).toMatchObject({ current: "small", effort: "high" });

  fake.push(init("m-small-1", "high"));
  await vi.waitFor(() => expect(events.some((e) => e.kind === "ready")).toBe(true));
  await session.setModel?.("big");
  expect(latest(events)).toMatchObject({ current: "big", effort: "max" });
  expect(fake.flags).toEqual([{ effortLevel: "max" }]);
});

test("the_agent_applied_values_replace_an_open_time_clamp", async () => {
  let answer: (v: unknown) => void = () => {};
  const late = new Promise((r) => {
    answer = r;
  });
  const { events, fake } = await open(
    snapshot({ model: "small", effort: "max" }),
    {},
    {
      getSettings: () => late,
    },
  );
  expect(latest(events)).toMatchObject({ current: "small", effort: "high" });
  answer({ applied: { model: "m-big-1", effort: "max" } });
  await settle();
  expect(latest(events)).toMatchObject({ current: "big", effort: "max" });
  expect(fake.flags).toEqual([]);
});

test("nothing_is_sent_without_a_choice", async () => {
  const { session, fake } = await open(snapshot({ model: "big", effort: "max" }));
  await session.setModel?.("small");
  await session.setModel?.("big");
  fake.push(init("m-small-1", "max"));
  await settle();
  expect(fake.flags).toEqual([]);
});

test("the_row_already_shown_wins_a_shared_resolved_id", async () => {
  const { events, session, fake } = await open(snapshot());
  await session.setModel?.("default");
  fake.push(init("m-big-1"));
  await vi.waitFor(() => expect(events.some((e) => e.kind === "ready")).toBe(true));
  await settle();
  expect(latest(events)).toMatchObject({ current: "default" });

  const named = await open(snapshot());
  await named.session.setModel?.("big");
  named.fake.push(init("m-big-1"));
  await settle();
  expect(latest(named.events)).toMatchObject({ current: "big" });
});

test("managed_policy_outranks_the_profile", async () => {
  const { events } = await open(
    snapshot({ managedEnvModel: "m-small-1" }),
    {},
    {},
    {
      settings: { env: { ANTHROPIC_MODEL: "m-big-1" } },
      stripAuthEnv: true,
    },
  );
  expect(latest(events)).toMatchObject({ current: "small" });
});

// Any read other than the one variable fails the test.
const guardedEnv = (entries: Dict, listing: boolean): NodeJS.ProcessEnv =>
  new Proxy(entries, {
    get(target, key) {
      if (typeof key === "string" && key.toUpperCase() === "ANTHROPIC_MODEL") return target[key];
      throw new Error(`read ${String(key)}`);
    },
    ownKeys(target) {
      if (!listing) throw new Error("listed the environment");
      return Reflect.ownKeys(target);
    },
  }) as NodeJS.ProcessEnv;

test("the_start_environment_is_read_one_key_at_a_time", async () => {
  const opts = { profile: false, blanked: new Set<string>() };
  const env = { ANTHROPIC_MODEL: "m-big-1", SECRET_TOKEN: "do-not-read" };
  expect(startEnvValue("ANTHROPIC_MODEL", opts, guardedEnv(env, false), "darwin")).toBe("m-big-1");
  const windows = { Anthropic_Model: "m-small-1", SECRET_TOKEN: "do-not-read" };
  expect(startEnvValue("ANTHROPIC_MODEL", opts, guardedEnv(windows, true), "win32")).toBe(
    "m-small-1",
  );
  expect(startEnvValue("ANTHROPIC_MODEL", opts, guardedEnv(windows, false), "darwin")).toBe(
    undefined,
  );
  expect(
    startEnvValue(
      "ANTHROPIC_MODEL",
      { profile: true, blanked: new Set<string>() },
      guardedEnv(env, false),
      "darwin",
    ),
  ).toBeUndefined();
  expect(
    startEnvValue(
      "ANTHROPIC_MODEL",
      { profile: false, blanked: new Set<string>(), extra: { ANTHROPIC_MODEL: "m-extra-1" } },
      guardedEnv(env, false),
      "darwin",
    ),
  ).toBe("m-extra-1");

  const { events } = await open(snapshot(), guardedEnv(windows, true), {}, {}, "win32");
  expect(latest(events)).toMatchObject({ current: "small" });
});

test("values_that_look_like_secrets_are_not_model_ids", () => {
  const key = `sk-ant-api03-${"Ab3dE6fG9h".repeat(9)}-xYz`;
  expect(key.includes("_")).toBe(false);
  expect(modelOverride(key)).toBeNull();
  expect(modelOverride("token=abc")).toBeNull();
  expect(modelOverride(`model-${"a1B2c3D4".repeat(5)}`)).toBeNull();
  for (const id of [
    "model-big-4-5",
    "model-big-4-5[1m]",
    "region.vendor.model-big-20250101-v1:0",
    "arn:cloud:models:region-1:123456789012:inference-profile/region.vendor.model-big-20250101-v1:0",
    "arn:cloud:models:region-1:123456789012:application-inference-profile/a1b2c3d4e5f6",
    "projects/project-1/locations/region-1/publishers/vendor/models/model-big@20250101",
  ]) {
    expect(modelOverride(id), id).toBe(id);
  }
});

test("an_applied_effort_holds_only_for_its_model", async () => {
  const { events, session, fake } = await open(
    snapshot({ model: "small", effort: "max" }),
    {},
    {
      getSettings: async () => ({ applied: { model: "m-small-1", effort: "high" } }),
    },
  );
  expect(latest(events)).toMatchObject({ current: "small", effort: "high" });
  await session.setModel?.("big");
  expect(latest(events)).toMatchObject({ current: "big", effort: "max" });
  expect(fake.flags).toEqual([]);
});

test("a_late_answer_counts_when_the_init_frame_had_no_effort", async () => {
  let answer: (v: unknown) => void = () => {};
  const late = new Promise((r) => {
    answer = r;
  });
  const { events, fake } = await open(
    snapshot({ model: "big", effort: "high" }),
    {},
    {
      getSettings: () => late,
    },
  );
  fake.push(init("m-big-1"));
  await vi.waitFor(() => expect(events.some((e) => e.kind === "ready")).toBe(true));
  answer({ applied: { model: "m-big-1", effort: "low" } });
  await settle();
  expect(latest(events)).toMatchObject({ current: "big", effort: "low" });
});

test("an_answer_belongs_to_the_model_it_was_asked_for", async () => {
  let answer: (v: unknown) => void = () => {};
  const late = new Promise((r) => {
    answer = r;
  });
  const { events, session, fake } = await open(
    snapshot({ model: "small", effort: "max" }),
    {},
    {
      getSettings: () => late,
    },
  );
  expect(latest(events)).toMatchObject({ current: "small", effort: "high" });
  await session.setModel?.("big");
  expect(latest(events)).toMatchObject({ current: "big", effort: "max" });
  answer({ applied: { effort: "high" } });
  await settle();
  expect(latest(events)).toMatchObject({ current: "big", effort: "max" });
  await session.setModel?.("small");
  expect(latest(events)).toMatchObject({ current: "small", effort: "high" });
  expect(fake.flags).toEqual([]);
});
