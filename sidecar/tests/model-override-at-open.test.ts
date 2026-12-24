import { expect, test, vi } from "vitest";
import { createClaudeBackend } from "../src/claude/backend.js";
import {
  modelOverride,
  type ReadSettings,
  readAgentSettings,
  type SettingsSnapshot,
} from "../src/claude/settings.js";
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

const fakeQuery = (over: Dict = {}) => {
  const flags: unknown[] = [];
  const queryFn = () => ({
    [Symbol.asyncIterator]: () => ({ next: () => new Promise(() => {}) }),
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
  return { queryFn, flags };
};

const params: StartParams = { sessionKey: "k1", cwd: "/tmp/work", claudePath: "/x" };

const snapshot = (s: Partial<SettingsSnapshot> = {}): ReadSettings =>
  vi.fn(async () => ({ model: null, effort: null, mode: null, ...s }));

const lastModels = async (events: AgentEvent[]) => {
  await new Promise((r) => setTimeout(r, 20));
  return events.filter((e) => e.kind === "models").at(-1) as
    | Extract<AgentEvent, { kind: "models" }>
    | undefined;
};

const open = async (
  read: ReadSettings,
  env: NodeJS.ProcessEnv,
  p: Partial<StartParams> = {},
  over: Dict = {},
) => {
  const fake = fakeQuery(over);
  const events: AgentEvent[] = [];
  const session = await createClaudeBackend(
    fake.queryFn as never,
    async () => "2.1.400",
    read,
    env,
  ).start({ ...params, ...p }, (e) => events.push(e));
  return { events, session, flags: fake.flags };
};

test("model_override_ids_only", () => {
  expect(modelOverride(undefined)).toBeUndefined();
  expect(modelOverride("")).toBeUndefined();
  expect(modelOverride("m-big-1")).toBe("m-big-1");
  expect(modelOverride("provider.m-big-1:0[1m]")).toBe("provider.m-big-1:0[1m]");
  expect(modelOverride("org/m@v2")).toBe("org/m@v2");
  expect(modelOverride("https://gateway.example.test/m")).toBeNull();
  expect(modelOverride("has space")).toBeNull();
  expect(modelOverride("x".repeat(201))).toBeNull();
  expect(modelOverride(7)).toBeNull();
});

test("settings_files_env_model_is_read", async () => {
  const read = (sources: unknown[]) =>
    readAgentSettings("/tmp/work", {
      resolve: async () => ({ effective: { model: "small" }, sources }),
      filter: () => ({}),
      platform: "darwin",
    });
  const user = (env: Dict) => ({ source: "user", settings: { env } });
  expect(await read([user({ ANTHROPIC_MODEL: "m-big-1", OTHER: "secret-value" })])).toEqual({
    model: "small",
    effort: null,
    mode: "default",
    envModel: "m-big-1",
  });
  expect((await read([user({ ANTHROPIC_MODEL: "not a model" })])).envModel).toBeNull();
  expect(await read([user({ OTHER: "secret-value" })])).not.toHaveProperty("envModel");
  const local = { source: "local", settings: { env: { ANTHROPIC_MODEL: "" } } };
  expect((await read([user({ ANTHROPIC_MODEL: "m-big-1" }), local])).envModel).toBe("");
  const managed = { source: "managed", settings: { env: { ANTHROPIC_MODEL: "m-small-1" } } };
  expect(await read([managed, user({ ANTHROPIC_MODEL: "m-big-1" })])).toMatchObject({
    managedEnvModel: "m-small-1",
    envModel: "m-big-1",
  });
});

test("start_environment_model_outranks_the_model_setting", async () => {
  const { events } = await open(snapshot({ model: "small" }), { ANTHROPIC_MODEL: "m-big-1" });
  expect(await lastModels(events)).toMatchObject({ current: "big" });
});

test("settings_env_outranks_the_start_environment", async () => {
  const { events } = await open(snapshot({ model: "small", envModel: "m-small-1" }), {
    ANTHROPIC_MODEL: "m-big-1",
  });
  expect(await lastModels(events)).toMatchObject({ current: "small" });
});

test("profile_env_outranks_the_settings_files", async () => {
  const { events } = await open(
    snapshot({ envModel: "m-small-1" }),
    {},
    {
      settings: { env: { ANTHROPIC_MODEL: "m-big-1" } },
      stripAuthEnv: true,
    },
  );
  expect(await lastModels(events)).toMatchObject({ current: "big" });

  const blanked = await open(
    snapshot({ model: "small", envModel: "m-big-1" }),
    {},
    {
      settings: { env: { ANTHROPIC_MODEL: "" } },
      stripAuthEnv: true,
    },
  );
  expect(await lastModels(blanked.events)).toMatchObject({ current: "small" });
});

test("a_profile_drops_the_start_environment_model", async () => {
  const { events } = await open(
    snapshot({ model: "small" }),
    { ANTHROPIC_MODEL: "m-big-1" },
    {
      settings: { env: {} },
      stripAuthEnv: true,
    },
  );
  expect(await lastModels(events)).toMatchObject({ current: "small" });
});

test("an_override_that_is_not_a_model_id_is_not_reported", async () => {
  const { events } = await open(snapshot({ model: "small" }), {
    ANTHROPIC_MODEL: "https://gateway.example.test",
  });
  const models = await lastModels(events);
  expect(models).toMatchObject({ current: null });
  expect(JSON.stringify(events)).not.toContain("gateway.example.test");
});

test("the_agent_applied_model_wins", async () => {
  const { events } = await open(
    snapshot({ model: "big" }),
    { ANTHROPIC_MODEL: "m-big-1" },
    {},
    { getSettings: async () => ({ applied: { model: "m-small-1" } }) },
  );
  expect(await lastModels(events)).toMatchObject({ current: "small" });
});

test("an_open_time_clamp_is_shown_not_sent", async () => {
  const { events, flags } = await open(snapshot({ model: "small", effort: "max" }), {});
  expect(await lastModels(events)).toMatchObject({ current: "small", effort: "high" });
  expect(flags).toEqual([]);
});

test("the_agent_reported_effort_is_not_reapplied", async () => {
  const queue: unknown[] = [];
  let waiter: ((r: IteratorResult<unknown>) => void) | undefined;
  const next = () =>
    new Promise<IteratorResult<unknown>>((resolve) => {
      if (queue.length > 0) resolve({ value: queue.shift(), done: false });
      else waiter = resolve;
    });
  const { events, flags } = await open(
    snapshot(),
    {},
    {},
    {
      [Symbol.asyncIterator]: () => ({ next }),
    },
  );
  const frame = {
    type: "system",
    subtype: "init",
    session_id: "s",
    model: "m-small-1",
    cwd: "/tmp/work",
    permissionMode: "default",
    mcp_servers: [],
    slash_commands: [],
    effort: "max",
  };
  if (waiter) waiter({ value: frame, done: false });
  else queue.push(frame);
  await vi.waitFor(() => expect(events.some((e) => e.kind === "ready")).toBe(true));
  expect(await lastModels(events)).toMatchObject({ current: "small", effort: "high" });
  expect(flags).toEqual([]);
});
