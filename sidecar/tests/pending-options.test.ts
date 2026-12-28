import { readFileSync } from "node:fs";
import { afterEach, expect, test, vi } from "vitest";
import type { AgentSession } from "../src/backend.js";
import { createClaudeBackend } from "../src/claude/backend.js";
import { PENDING_APPLY_MAX_MS } from "../src/claude/limits.js";
import type { ReadSettings, SettingsSnapshot } from "../src/claude/settings.js";
import type { AgentEvent, StartParams } from "../src/protocol.js";

type Dict = Record<string, unknown>;
type Behave = "ok" | "reject" | "never";
type Control = "setModel" | "applyFlagSettings" | "setPermissionMode";
type Timing = {
  case: string;
  answeredMs: Record<string, { askedMs: number; answeredMs: number; ok: boolean }>;
  hookEndMs?: number;
  promptMs: number;
  initMs: number;
  initMode: string;
  firstRequest: { model: string; effort: string };
  framesBeforePrompt: string[];
};

const timings = JSON.parse(
  readFileSync(new URL("../../fixtures/release-1-0/start-timings.json", import.meta.url), "utf8"),
) as Timing[];
const racyall = timings.find((t) => t.case === "racyall") as Timing;

const rows = ["sample-model-a", "sample-model-b", "sample-model-c"].map((value) => ({
  value,
  displayName: value.replace("sample-model-", "Sample "),
  description: "",
  supportedEffortLevels: ["low", "medium", "high"],
}));

const U1 = "00000000-0000-4000-8000-000000000001";
const U2 = "00000000-0000-4000-8000-000000000002";

const textOf = (m: Dict): string => {
  const content = (m.message as { content: unknown }).content;
  if (typeof content === "string") return content;
  return (content as { type: string; text?: string }[])
    .filter((b) => b.type === "text")
    .map((b) => b.text)
    .join("");
};

// The agent as the release probe saw it: it answers nothing until its start hooks end, and sends
// its init frame only once the hooks have ended and it has read the first prompt.
const makeAgent = (
  o: { models?: "held" | "absent"; behave?: Partial<Record<Control, Behave>> } = {},
) => {
  const log: string[] = [];
  const asked: Record<string, number> = {};
  const userTexts: string[] = [];
  const atHookEnd: (() => void)[] = [];
  let hookDone = false;
  let mode = "default";
  let readFirst = false;
  let initSent = false;
  let openGate: () => void = () => {};
  let failGate: (e: Error) => void = () => {};
  const gate = new Promise<void>((resolve, reject) => {
    openGate = resolve;
    failGate = reject;
  });
  gate.catch(() => {});
  const frames: unknown[] = [];
  let waiter: ((r: IteratorResult<unknown>) => void) | undefined;
  const push = (m: unknown) => {
    frames.push(m);
    if (waiter) {
      const w = waiter;
      waiter = undefined;
      w({ value: frames.shift(), done: false });
    }
  };
  const afterHook = (f: () => void) => {
    if (hookDone) f();
    else atHookEnd.push(f);
  };
  const maybeInit = () => {
    if (!hookDone || !readFirst || initSent) return;
    initSent = true;
    push({
      type: "system",
      subtype: "init",
      session_id: "00000000-0000-4000-8000-000000000000",
      model: "sample-model-a",
      cwd: "/tmp/work",
      permissionMode: mode,
      mcp_servers: [],
      slash_commands: [],
    });
  };
  const control = (name: Control, arg: unknown, onOk: () => void = () => {}) => {
    log.push(`ask ${name} ${typeof arg === "string" ? arg : JSON.stringify(arg)}`);
    asked[name] = Date.now();
    const b = o.behave?.[name] ?? "ok";
    if (b === "never") return new Promise<void>(() => {});
    return new Promise<void>((resolve, reject) =>
      afterHook(() =>
        setTimeout(() => {
          if (b === "reject") {
            log.push(`refused ${name}`);
            reject(new Error(`fake ${name} refusal`));
          } else {
            onOk();
            log.push(`answered ${name}`);
            resolve();
          }
        }, 2),
      ),
    );
  };
  const queryFn = ({ prompt }: { prompt: AsyncIterable<unknown>; options: Dict }) => {
    void (async () => {
      for await (const m of prompt) {
        const text = textOf(m as Dict);
        log.push(`user ${text}`);
        userTexts.push(text);
        readFirst = true;
        maybeInit();
      }
    })().catch(() => {});
    const q: Dict = {
      [Symbol.asyncIterator]: () => ({
        next: () =>
          new Promise<IteratorResult<unknown>>((resolve) => {
            if (frames.length > 0) resolve({ value: frames.shift(), done: false });
            else waiter = resolve;
          }),
        return: async () => ({ value: undefined, done: true as const }),
      }),
      interrupt: async () => {
        log.push("interrupt");
      },
      setModel: (m: string) => control("setModel", m),
      applyFlagSettings: (s: unknown) => control("applyFlagSettings", s),
      setPermissionMode: (m: string) =>
        control("setPermissionMode", m, () => {
          mode = m;
        }),
      close: () => {
        log.push("close");
      },
    };
    if (o.models !== "absent") {
      q.supportedModels = () => {
        log.push("ask supportedModels");
        return gate.then(() => {
          log.push("answered supportedModels");
          return rows;
        });
      };
    }
    return q;
  };
  const hookEnd = () => {
    hookDone = true;
    for (const f of atHookEnd.splice(0)) f();
    openGate();
    maybeInit();
  };
  const sent = () =>
    log.filter((l) => /^ask (setModel|applyFlagSettings|setPermissionMode) /.test(l));
  return {
    queryFn,
    log,
    asked,
    userTexts,
    sent,
    hookEnd,
    failModels: (e = new Error("fake listing failure")) => failGate(e),
    mode: () => mode,
  };
};

const params: StartParams = { sessionKey: "k1", cwd: "/tmp/work", claudePath: "/opt/fake-agent/x" };

const noSettings: ReadSettings = async () => ({ model: null, effort: null, mode: null });

type Opened = {
  session: AgentSession;
  agent: ReturnType<typeof makeAgent>;
  events: AgentEvent[];
};

const open = async (
  o: Parameters<typeof makeAgent>[0] = {},
  read: ReadSettings = noSettings,
): Promise<Opened> => {
  const agent = makeAgent(o);
  const events: AgentEvent[] = [];
  const session = await createClaudeBackend(
    agent.queryFn as never,
    async () => "2.1.400",
    read,
    {},
    "darwin",
  ).start(params, (e) => events.push(e));
  return { session, agent, events };
};

const settle = () => new Promise((r) => setTimeout(r, 30));

// Microtask turns only, so a faked clock does not move.
const turns = async (n = 50) => {
  for (let i = 0; i < n; i++) await Promise.resolve();
};

const ofKind = (events: AgentEvent[], kind: string) =>
  events.filter((e) => (e as { kind: string }).kind === kind) as unknown as Dict[];

const notices = (events: AgentEvent[]) => ofKind(events, "notice").map((e) => e.text as string);

const setMode = (s: AgentSession, mode: string) => s.setMode(mode as never);
const setModel = (s: AgentSession, model: string) =>
  (s as unknown as { setModel: (m: string) => Promise<unknown> }).setModel(model);
const setEffort = (s: AgentSession, level: string) =>
  (s as unknown as { setEffort: (l: string) => Promise<unknown> }).setEffort(level);
const prompt = (s: AgentSession, text: string, uuid?: string) =>
  s.prompt(text, (uuid ? { uuid } : undefined) as never);

const before = (log: string[], a: string, b: string) => {
  const i = log.indexOf(a);
  const j = log.indexOf(b);
  expect(i, a).toBeGreaterThanOrEqual(0);
  expect(j, b).toBeGreaterThanOrEqual(0);
  expect(i, `${a} before ${b}`).toBeLessThan(j);
};

afterEach(() => {
  vi.useRealTimers();
});

test("options_asked_before_the_answer_apply_after_it", async () => {
  for (const t of timings) expect(t.framesBeforePrompt, t.case).not.toContain("init");
  const { model, effort } = racyall.firstRequest;
  const { session, agent, events } = await open();
  expect(await setMode(session, racyall.initMode)).toEqual({ queued: true });
  expect(await setModel(session, model)).toEqual({ queued: true });
  expect(await setEffort(session, effort)).toEqual({ queued: true });
  await settle();
  expect(agent.sent()).toEqual([]);
  expect(ofKind(events, "optionsQueued")).toEqual([
    { kind: "optionsQueued", mode: "plan" },
    { kind: "optionsQueued", mode: "plan", model },
    { kind: "optionsQueued", mode: "plan", model, effort },
  ]);

  const queuedAt = events.length;
  agent.hookEnd();
  await vi.waitFor(() => expect(agent.log).toContain("answered setPermissionMode"));
  expect(agent.sent()).toEqual([
    `ask setModel ${model}`,
    `ask applyFlagSettings {"effortLevel":"${effort}"}`,
    "ask setPermissionMode plan",
  ]);
  before(agent.log, "answered setModel", `ask applyFlagSettings {"effortLevel":"${effort}"}`);
  before(agent.log, "answered applyFlagSettings", "ask setPermissionMode plan");
  expect(agent.mode()).toBe(racyall.initMode);

  await vi.waitFor(() =>
    expect(ofKind(events.slice(queuedAt), "modeChanged")).toContainEqual({
      kind: "modeChanged",
      mode: "plan",
    }),
  );
  const models = ofKind(events.slice(queuedAt), "models");
  expect(models.at(-1)).toMatchObject({ current: model, effort });
});

test("the_last_pick_wins", async () => {
  const { session, agent, events } = await open();
  await setMode(session, "plan");
  await setMode(session, "acceptEdits");
  expect(ofKind(events, "optionsQueued").at(-1)).toEqual({
    kind: "optionsQueued",
    mode: "acceptEdits",
  });
  agent.hookEnd();
  await vi.waitFor(() => expect(agent.log).toContain("answered setPermissionMode"));
  await settle();
  expect(agent.sent()).toEqual(["ask setPermissionMode acceptEdits"]);
});

test("bypass_is_refused_before_queueing", async () => {
  const { session, agent, events } = await open();
  await expect(setMode(session, "bypassPermissions")).rejects.toThrow();
  await expect(setEffort(session, "turbo-fake")).rejects.toThrow();
  expect(ofKind(events, "optionsQueued")).toEqual([]);
  agent.hookEnd();
  await vi.waitFor(() => expect(ofKind(events, "models").length).toBeGreaterThan(0));
  await settle();
  expect(agent.sent()).toEqual([]);
  expect(JSON.stringify(agent.log)).not.toContain("bypassPermissions");
});

test("nothing_is_sent_unasked", async () => {
  const { agent, events } = await open();
  await settle();
  agent.hookEnd();
  await vi.waitFor(() => expect(ofKind(events, "models").length).toBeGreaterThan(0));
  await settle();
  expect(agent.sent()).toEqual([]);
  expect(ofKind(events, "optionsQueued")).toEqual([]);
});

test("a_prompt_while_waiting_follows_the_pending_options", async () => {
  const { session, agent } = await open();
  await setMode(session, "plan");
  await prompt(session, "first");
  await prompt(session, "second");
  await settle();
  expect(agent.userTexts).toEqual([]);

  agent.hookEnd();
  await vi.waitFor(() => expect(agent.userTexts).toEqual(["first", "second"]));
  before(agent.log, "answered setPermissionMode", "user first");
  before(agent.log, "user first", "user second");
});

test("a_prompt_without_pending_options_goes_at_once", async () => {
  const { session, agent } = await open();
  await prompt(session, "right away");
  await vi.waitFor(() => expect(agent.userTexts).toEqual(["right away"]));
  expect(agent.log).not.toContain("answered supportedModels");
  agent.hookEnd();
});

test("waiting_ends_when_supported_models_fails", async () => {
  const failed = await open();
  await setMode(failed.session, "plan");
  await prompt(failed.session, "held");
  await settle();
  expect(failed.agent.sent()).toEqual([]);
  failed.agent.failModels();
  await vi.waitFor(() => expect(failed.agent.sent()).toEqual(["ask setPermissionMode plan"]));
  await settle();
  expect(failed.agent.userTexts).toEqual([]);
  failed.agent.hookEnd();
  await vi.waitFor(() => expect(failed.agent.userTexts).toEqual(["held"]));
  before(failed.agent.log, "answered setPermissionMode", "user held");

  const absent = await open({ models: "absent" });
  expect(await setMode(absent.session, "plan")).toEqual({ queued: false });
  expect(absent.agent.sent()).toEqual(["ask setPermissionMode plan"]);
  await prompt(absent.session, "after");
  absent.agent.hookEnd();
  await vi.waitFor(() => expect(absent.agent.userTexts).toEqual(["after"]));
});

test("a_failed_pending_option_is_a_notice", async () => {
  const { session, agent, events } = await open({ behave: { setModel: "reject" } });
  await setModel(session, "sample-model-b");
  await setMode(session, "plan");
  await prompt(session, "held");
  agent.hookEnd();
  await vi.waitFor(() => expect(agent.userTexts).toEqual(["held"]));
  expect(notices(events)).toContain("Could not set the model: fake setModel refusal");
  expect(agent.sent()).toEqual(["ask setModel sample-model-b", "ask setPermissionMode plan"]);
  before(agent.log, "refused setModel", "ask setPermissionMode plan");
  before(agent.log, "answered setPermissionMode", "user held");
  expect(ofKind(events, "promptsReturned")).toEqual([]);
});

test("a_failed_pending_mode_holds_back_the_message", async () => {
  const { session, agent, events } = await open({ behave: { setPermissionMode: "reject" } });
  await setMode(session, "plan");
  await prompt(session, "first held", U1);
  await prompt(session, "second held", U2);
  agent.hookEnd();
  await vi.waitFor(() => expect(ofKind(events, "promptsReturned")).toHaveLength(1));
  expect(ofKind(events, "promptsReturned")[0]).toEqual({
    kind: "promptsReturned",
    prompts: [
      { uuid: U1, text: "first held" },
      { uuid: U2, text: "second held" },
    ],
  });
  const reason = "fake setPermissionMode refusal";
  expect(notices(events)).toContain(`Could not set the mode: ${reason}; your message was not sent`);
  expect(notices(events)).not.toContain(`Could not set the mode: ${reason}`);
  await settle();
  expect(agent.userTexts).toEqual([]);

  await prompt(session, "sent later");
  await vi.waitFor(() => expect(agent.userTexts).toEqual(["sent later"]));
});

const fakeClock = () =>
  vi.useFakeTimers({
    toFake: [
      "setTimeout",
      "clearTimeout",
      "setInterval",
      "clearInterval",
      "setImmediate",
      "clearImmediate",
      "Date",
      "performance",
    ],
  });

test("a_pending_option_that_never_answers_times_out", async () => {
  fakeClock();
  const mode = await open({ behave: { setPermissionMode: "never" } });
  await setMode(mode.session, "plan");
  await prompt(mode.session, "held", U1);
  mode.agent.hookEnd();
  await turns();
  await vi.advanceTimersByTimeAsync(0);
  expect(mode.agent.sent()).toEqual(["ask setPermissionMode plan"]);
  const askedAt = mode.agent.asked.setPermissionMode as number;
  await vi.advanceTimersByTimeAsync(askedAt + PENDING_APPLY_MAX_MS - 1 - Date.now());
  await turns();
  expect(ofKind(mode.events, "promptsReturned")).toEqual([]);
  expect(notices(mode.events).filter((n) => n.startsWith("Could not set"))).toEqual([]);
  await vi.advanceTimersByTimeAsync(1);
  await turns();
  expect(ofKind(mode.events, "promptsReturned")).toEqual([
    { kind: "promptsReturned", prompts: [{ uuid: U1, text: "held" }] },
  ]);
  expect(notices(mode.events)).toContain(
    "Could not set the mode: the agent did not answer; your message was not sent",
  );
  expect(mode.agent.userTexts).toEqual([]);

  const model = await open({ behave: { setModel: "never" } });
  await setModel(model.session, "sample-model-b");
  await prompt(model.session, "held too");
  model.agent.hookEnd();
  await turns();
  await vi.advanceTimersByTimeAsync(0);
  expect(model.agent.sent()).toEqual(["ask setModel sample-model-b"]);
  const modelAskedAt = model.agent.asked.setModel as number;
  await vi.advanceTimersByTimeAsync(modelAskedAt + PENDING_APPLY_MAX_MS - 1 - Date.now());
  await turns();
  expect(model.agent.userTexts).toEqual([]);
  await vi.advanceTimersByTimeAsync(1);
  await turns();
  expect(notices(model.events)).toContain("Could not set the model: the agent did not answer");
  expect(model.agent.userTexts).toEqual(["held too"]);
  expect(ofKind(model.events, "promptsReturned")).toEqual([]);
});

test("stop_returns_held_messages", async () => {
  const stopped = await open();
  await setMode(stopped.session, "plan");
  await prompt(stopped.session, "held", U1);
  await stopped.session.interrupt();
  await vi.waitFor(() =>
    expect(ofKind(stopped.events, "promptsReturned")).toEqual([
      { kind: "promptsReturned", prompts: [{ uuid: U1, text: "held" }] },
    ]),
  );
  stopped.agent.hookEnd();
  await vi.waitFor(() => expect(stopped.agent.log).toContain("answered setPermissionMode"));
  await settle();
  expect(stopped.agent.userTexts).toEqual([]);

  const closed = await open();
  await setMode(closed.session, "plan");
  await prompt(closed.session, "held", U2);
  await closed.session.close();
  closed.agent.hookEnd();
  await settle();
  expect(ofKind(closed.events, "promptsReturned")).toEqual([]);
  expect(closed.agent.userTexts).toEqual([]);
  expect(closed.agent.sent()).toEqual([]);
});

test("after_the_answer_calls_go_straight_through", async () => {
  const { session, agent, events } = await open();
  agent.hookEnd();
  await vi.waitFor(() => expect(ofKind(events, "models").length).toBeGreaterThan(0));
  expect(await setMode(session, "plan")).toEqual({ queued: false });
  expect(agent.sent()).toEqual(["ask setPermissionMode plan"]);
  expect(await setModel(session, "sample-model-c")).toEqual({ queued: false });
  expect(await setEffort(session, "high")).toEqual({ queued: false });
  expect(agent.sent()).toEqual([
    "ask setPermissionMode plan",
    "ask setModel sample-model-c",
    'ask applyFlagSettings {"effortLevel":"high"}',
  ]);
  expect(ofKind(events, "optionsQueued")).toEqual([]);
});

test("a_pending_mode_wins_over_the_settings_mode", async () => {
  const held = () => {
    let answer: (s: SettingsSnapshot) => void = () => {};
    const read = vi.fn(
      () =>
        new Promise<SettingsSnapshot>((r) => {
          answer = r;
        }),
    );
    return { read: read as unknown as ReadSettings, answer: (s: SettingsSnapshot) => answer(s) };
  };
  const fromFiles = { model: null, effort: null, mode: "acceptEdits" } as SettingsSnapshot;

  const plain = held();
  const control = await open({}, plain.read);
  plain.answer(fromFiles);
  control.agent.hookEnd();
  await vi.waitFor(() =>
    expect(ofKind(control.events, "settingsMode")).toEqual([
      { kind: "settingsMode", mode: "acceptEdits" },
    ]),
  );

  const picked = held();
  const { session, agent, events } = await open({}, picked.read);
  await setMode(session, "plan");
  picked.answer(fromFiles);
  await settle();
  agent.hookEnd();
  await vi.waitFor(() => expect(agent.log).toContain("answered setPermissionMode"));
  await settle();
  expect(ofKind(events, "settingsMode")).toEqual([]);
});
