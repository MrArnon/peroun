import { expect, test, vi } from "vitest";
import { createClaudeBackend } from "../src/claude/backend.js";
import type { ReadSettings, SettingsSnapshot } from "../src/claude/settings.js";
import type { AgentEvent, StartParams } from "../src/protocol.js";

type Dict = Record<string, unknown>;

type Row = {
  value: string;
  displayName: string;
  description: string;
  supportedEffortLevels: string[];
};

const rows: Row[] = [
  {
    value: "default",
    displayName: "Default",
    description: "",
    supportedEffortLevels: ["low", "medium", "high", "xhigh", "max"],
  },
  {
    value: "big",
    displayName: "Big",
    description: "",
    supportedEffortLevels: ["low", "medium", "high"],
  },
  { value: "small", displayName: "Small", description: "", supportedEffortLevels: ["low", "high"] },
];

const fakeQuery = (over: { getSettings?: () => Promise<unknown> } = {}) => {
  const queue: unknown[] = [];
  const prompts: unknown[] = [];
  const modes: string[] = [];
  let options: Dict = {};
  let started = 0;
  let waiter: ((r: IteratorResult<unknown>) => void) | undefined;
  const flush = () => {
    if (waiter && queue.length > 0) {
      const w = waiter;
      waiter = undefined;
      w({ value: queue.shift(), done: false });
    }
  };
  const queryFn = ({ prompt, options: o }: { prompt: AsyncIterable<unknown>; options: Dict }) => {
    options = o;
    started += 1;
    void (async () => {
      for await (const m of prompt) prompts.push(m);
    })().catch(() => {});
    return {
      [Symbol.asyncIterator]: () => ({
        next: () =>
          new Promise<IteratorResult<unknown>>((resolve) => {
            waiter = resolve;
            flush();
          }),
        return: async () => ({ value: undefined, done: true as const }),
      }),
      interrupt: async () => {},
      setPermissionMode: async (m: string) => {
        modes.push(m);
      },
      supportedModels: async () => rows,
      setModel: async () => {},
      applyFlagSettings: async () => {},
      ...(over.getSettings ? { getSettings: over.getSettings } : {}),
      close: () => {},
    };
  };
  return {
    queryFn,
    prompts,
    modes,
    options: () => options,
    started: () => started,
    push: (m: unknown) => {
      queue.push(m);
      flush();
    },
  };
};

type Fake = ReturnType<typeof fakeQuery>;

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

const snapshot = (s: Partial<SettingsSnapshot> = {}): SettingsSnapshot => ({
  model: null,
  effort: null,
  mode: null,
  ...s,
});

const answers = (s: Partial<SettingsSnapshot> = {}) => vi.fn<ReadSettings>(async () => snapshot(s));

const deferred = <T>() => {
  let resolve: (v: T) => void = () => {};
  const promise = new Promise<T>((r) => {
    resolve = r;
  });
  return { promise, resolve };
};

const open = (
  fake: Fake,
  readSettings: ReadSettings,
  events: AgentEvent[],
  p: Partial<StartParams> = {},
) =>
  createClaudeBackend(fake.queryFn as never, async () => "2.1.400", readSettings).start(
    { ...params, ...p },
    (e) => events.push(e),
  );

const models = (events: AgentEvent[]) =>
  events.filter((e): e is Extract<AgentEvent, { kind: "models" }> => e.kind === "models");

const settingsModes = (events: AgentEvent[]) =>
  events.filter((e) => (e as { kind: string }).kind === "settingsMode") as unknown as Array<{
    kind: string;
    mode: string;
  }>;

const readyArrived = (events: AgentEvent[]) => events.some((e) => e.kind === "ready");

const settle = () => new Promise((r) => setTimeout(r, 20));

// Waits until every read the backend asked for has answered, then lets the answers land.
const allRead = async (read: ReturnType<typeof answers>) => {
  await vi.waitFor(() => expect(read).toHaveBeenCalled());
  await Promise.all(read.mock.results.map((r) => r.value));
  await settle();
};

test("settings_mode_sent_when_no_mode_requested", async () => {
  const events: AgentEvent[] = [];
  const fake = fakeQuery();
  const read = answers({ mode: "plan" });
  await open(fake, read, events);
  await vi.waitFor(() => expect(settingsModes(events)).toHaveLength(1));
  expect(settingsModes(events)[0]).toEqual({ kind: "settingsMode", mode: "plan" });
  expect(read).toHaveBeenCalledWith("/tmp/work");
  expect(readyArrived(events)).toBe(false);
  expect(fake.prompts).toEqual([]);

  fake.push(init("big"));
  await vi.waitFor(() => expect(readyArrived(events)).toBe(true));
  await settle();
  expect(settingsModes(events)).toHaveLength(1);
});

test("no_settings_mode_when_a_mode_is_requested", async () => {
  const events: AgentEvent[] = [];
  const fake = fakeQuery();
  const read = answers({ mode: "plan" });
  await open(fake, read, events, { permissionMode: "auto" });
  await vi.waitFor(() => expect(models(events).length).toBeGreaterThan(0));
  await allRead(read);
  expect(settingsModes(events)).toHaveLength(0);

  fake.push(init("big", { permissionMode: "auto" }));
  await vi.waitFor(() => expect(readyArrived(events)).toBe(true));
  await settle();
  expect(settingsModes(events)).toHaveLength(0);
  expect(fake.options().permissionMode).toBe("auto");
});

test("profile_mode_wins", async () => {
  const events: AgentEvent[] = [];
  const fake = fakeQuery();
  const read = answers({ mode: "plan" });
  await open(fake, read, events, {
    settings: { permissions: { defaultMode: "acceptEdits" } },
  });
  await vi.waitFor(() => expect(settingsModes(events)).toHaveLength(1));
  await allRead(read);
  expect(settingsModes(events)).toEqual([{ kind: "settingsMode", mode: "acceptEdits" }]);
});

test("current_model_known_before_the_first_prompt", async () => {
  const cases: Array<[Partial<StartParams>, Partial<SettingsSnapshot>, string]> = [
    [{}, { model: "small" }, "small"],
    [{ settings: { model: "big" } }, { model: "small" }, "big"],
    [{}, {}, "default"],
  ];
  for (const [p, snap, current] of cases) {
    const events: AgentEvent[] = [];
    const fake = fakeQuery();
    const read = answers(snap);
    await open(fake, read, events, p);
    await vi.waitFor(() => expect(models(events).length).toBeGreaterThan(0));
    await allRead(read);
    expect(models(events).at(-1)).toMatchObject({ current });
    expect(
      models(events)
        .at(-1)
        ?.models.map((m) => m.value),
    ).toEqual(["default", "big", "small"]);
    expect(readyArrived(events)).toBe(false);
    expect(fake.prompts).toEqual([]);
  }
});

test("effort_known_before_the_first_prompt", async () => {
  const withAgent: AgentEvent[] = [];
  const getSettings = vi.fn(async () => ({ applied: { effort: "high" } }));
  const fake = fakeQuery({ getSettings });
  const read = answers({ model: "big", effort: "low" });
  await open(fake, read, withAgent);
  await allRead(read);
  await vi.waitFor(() =>
    expect(models(withAgent).at(-1)).toMatchObject({ current: "big", effort: "high" }),
  );
  expect(getSettings).toHaveBeenCalled();

  const without: AgentEvent[] = [];
  const plain = fakeQuery();
  const plainRead = answers({ model: "big", effort: "low" });
  await open(plain, plainRead, without);
  await allRead(plainRead);
  await vi.waitFor(() =>
    expect(models(without).at(-1)).toMatchObject({ current: "big", effort: "low" }),
  );
  expect(readyArrived(withAgent) || readyArrived(without)).toBe(false);
});

test("effort_clamped_to_the_model_levels", async () => {
  const events: AgentEvent[] = [];
  const fake = fakeQuery();
  const read = answers({ model: "small", effort: "max" });
  await open(fake, read, events);
  await allRead(read);
  await vi.waitFor(() =>
    expect(models(events).at(-1)).toMatchObject({ current: "small", effort: "high" }),
  );
});

test("agent_report_replaces_the_guess", async () => {
  const events: AgentEvent[] = [];
  const late = deferred<SettingsSnapshot>();
  const lateApplied = deferred<unknown>();
  const fake = fakeQuery({ getSettings: () => lateApplied.promise });
  const read = vi.fn<ReadSettings>(() => late.promise);
  await open(fake, read, events);
  await vi.waitFor(() => expect(models(events).length).toBeGreaterThan(0));

  fake.push(init("big", { effort: "medium" }));
  await vi.waitFor(() =>
    expect(models(events).at(-1)).toMatchObject({ current: "big", effort: "medium" }),
  );

  late.resolve(snapshot({ model: "small", effort: "high", mode: "plan" }));
  lateApplied.resolve({ applied: { effort: "low" } });
  await settle();
  expect(models(events).at(-1)).toMatchObject({ current: "big", effort: "medium" });
  expect(settingsModes(events)).toHaveLength(0);
});

test.each(["hangs", "rejects"])(
  "settings_read_failure_or_hang_never_delays_the_session: the read %s",
  async (how) => {
    const events: AgentEvent[] = [];
    const fail = () =>
      how === "hangs"
        ? new Promise<never>(() => {})
        : Promise.reject(new Error("settings unreadable"));
    const fake = fakeQuery({ getSettings: fail });
    const read = vi.fn<ReadSettings>(fail);
    const started = open(fake, read, events);
    const late = new Promise<never>((_, reject) =>
      setTimeout(() => reject(new Error("start waited for the settings read")), 500),
    );
    const session = await Promise.race([started, late]);
    expect(read).toHaveBeenCalledWith("/tmp/work");

    await vi.waitFor(() => expect(models(events)).toHaveLength(1));
    expect(models(events)[0]?.models.map((m) => m.value)).toEqual(["default", "big", "small"]);

    await session.prompt("hi");
    await vi.waitFor(() => expect(fake.prompts).toHaveLength(1));
  },
);

test("bypass_from_settings_is_shown_not_sent", async () => {
  const events: AgentEvent[] = [];
  const fake = fakeQuery();
  const read = answers({ mode: "bypassPermissions" });
  await open(fake, read, events);
  await vi.waitFor(() => expect(settingsModes(events)).toHaveLength(1));
  expect(settingsModes(events)[0]).toEqual({ kind: "settingsMode", mode: "bypassPermissions" });
  await allRead(read);

  fake.push(init("big"));
  await vi.waitFor(() => expect(readyArrived(events)).toBe(true));
  await settle();
  expect(fake.modes).toEqual([]);
  expect(fake.options().permissionMode).toBeUndefined();
  expect(fake.started()).toBe(1);
});

test("no_prompt_sent_by_open_time_reads", async () => {
  const events: AgentEvent[] = [];
  const getSettings = vi.fn(async () => ({ applied: { effort: "high" } }));
  const fake = fakeQuery({ getSettings });
  const read = answers({ model: "small", effort: "low", mode: "plan" });
  await open(fake, read, events);
  await vi.waitFor(() => expect(models(events).length).toBeGreaterThan(0));
  await allRead(read);
  await vi.waitFor(() => expect(getSettings).toHaveBeenCalled());
  await Promise.all(getSettings.mock.results.map((r) => r.value));
  await settle();
  expect(fake.prompts).toEqual([]);
  expect(fake.started()).toBe(1);
  expect(readyArrived(events)).toBe(false);
});
