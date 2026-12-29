import { afterEach, expect, test, vi } from "vitest";
import type { AgentSession } from "../src/backend.js";
import { createClaudeBackend } from "../src/claude/backend.js";
import { PENDING_APPLY_MAX_MS } from "../src/claude/limits.js";
import type { ReadSettings } from "../src/claude/settings.js";
import type { AgentEvent, StartParams } from "../src/protocol.js";

type Dict = Record<string, unknown>;
type Behave = "ok" | "reject" | "never";
type Control = "setModel" | "applyFlagSettings" | "setPermissionMode";

const rows = ["sample-model-a", "sample-model-b", "sample-model-c"].map((value) => ({
  value,
  displayName: value.replace("sample-model-", "Sample "),
  description: "",
  supportedEffortLevels: ["low", "medium", "high"],
}));

// Plan 9's fake agent: it answers nothing until its start hooks end.
const makeAgent = (behave: Partial<Record<Control, Behave>> = {}) => {
  const log: string[] = [];
  const atHookEnd: (() => void)[] = [];
  let hookDone = false;
  let openGate: () => void = () => {};
  const gate = new Promise<void>((resolve) => {
    openGate = resolve;
  });
  const afterHook = (f: () => void) => {
    if (hookDone) f();
    else atHookEnd.push(f);
  };
  const control = (name: Control, arg: unknown) => {
    log.push(`ask ${name} ${typeof arg === "string" ? arg : JSON.stringify(arg)}`);
    const b = behave[name] ?? "ok";
    if (b === "never") return new Promise<void>(() => {});
    return new Promise<void>((resolve, reject) =>
      afterHook(() =>
        setTimeout(() => {
          if (b === "reject") {
            log.push(`refused ${name}`);
            reject(new Error(`fake ${name} refusal`));
          } else {
            log.push(`answered ${name}`);
            resolve();
          }
        }, 2),
      ),
    );
  };
  const queryFn = ({ prompt }: { prompt: AsyncIterable<unknown>; options: Dict }) => {
    void (async () => {
      for await (const _ of prompt) log.push("user");
    })().catch(() => {});
    return {
      [Symbol.asyncIterator]: () => ({
        next: () => new Promise<IteratorResult<unknown>>(() => {}),
        return: async () => ({ value: undefined, done: true as const }),
      }),
      interrupt: async () => {},
      setModel: (m: string) => control("setModel", m),
      applyFlagSettings: (s: unknown) => control("applyFlagSettings", s),
      setPermissionMode: (m: string) => control("setPermissionMode", m),
      supportedModels: () => {
        log.push("ask supportedModels");
        return gate.then(() => {
          log.push("answered supportedModels");
          return rows;
        });
      },
      close: () => {},
    };
  };
  const hookEnd = () => {
    hookDone = true;
    for (const f of atHookEnd.splice(0)) f();
    openGate();
  };
  const sent = () =>
    log.filter((l) => /^ask (setModel|applyFlagSettings|setPermissionMode) /.test(l));
  return { queryFn, log, sent, hookEnd };
};

const params: StartParams = { sessionKey: "k1", cwd: "/tmp/work", claudePath: "/opt/fake-agent/x" };

const noSettings: ReadSettings = async () => ({ model: null, effort: null, mode: null });

const open = async (
  behave: Partial<Record<Control, Behave>> = {},
  read: ReadSettings = noSettings,
) => {
  const agent = makeAgent(behave);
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

const turns = async (n = 50) => {
  for (let i = 0; i < n; i++) await Promise.resolve();
};

const ofKind = (events: AgentEvent[], kind: string) =>
  events.filter((e) => (e as { kind: string }).kind === kind) as unknown as Dict[];
const lists = (events: AgentEvent[]) => ofKind(events, "models");
const notices = (events: AgentEvent[]) => ofKind(events, "notice").map((e) => e.text as string);
const failures = (events: AgentEvent[]) => notices(events).filter((n) => n.startsWith("Could not"));

const setModel = (s: AgentSession, model: string) =>
  (s as unknown as { setModel: (m: string) => Promise<unknown> }).setModel(model);
const setEffort = (s: AgentSession, level: string) =>
  (s as unknown as { setEffort: (l: string) => Promise<unknown> }).setEffort(level);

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

// Lets the agent's answer through, then moves the faked clock by a small step.
const answerAndWait = async (agent: ReturnType<typeof makeAgent>, ms: number) => {
  agent.hookEnd();
  await turns();
  await vi.advanceTimersByTimeAsync(ms);
  await turns();
};

afterEach(() => {
  vi.useRealTimers();
});

test("the_list_shows_before_a_pending_pick_applies", async () => {
  fakeClock();
  expect(PENDING_APPLY_MAX_MS).toBe(30_000);
  const { session, agent, events } = await open({ setModel: "never" });
  expect(await setModel(session, "sample-model-b")).toEqual({ queued: true });
  await turns();
  expect(lists(events)).toEqual([]);

  await answerAndWait(agent, 1_000);
  expect(agent.log).toContain("answered supportedModels");
  expect(agent.sent()).toEqual(["ask setModel sample-model-b"]);
  expect(agent.log).not.toContain("answered setModel");
  expect(lists(events).length, "the list is out well before 30 s").toBeGreaterThan(0);
  expect((lists(events)[0].models as { value: string }[]).map((m) => m.value)).toEqual(
    rows.map((r) => r.value),
  );
  expect(failures(events)).toEqual([]);

  const firstList = events.indexOf(lists(events)[0] as unknown as AgentEvent);
  const queued = ofKind(events, "optionsQueued");
  expect(queued.length).toBeGreaterThan(0);
  for (const q of ofKind(events.slice(firstList), "optionsQueued")) {
    expect(q, "the pill keeps its pending wording").toMatchObject({ model: "sample-model-b" });
  }
  expect(queued.at(-1)).toMatchObject({ model: "sample-model-b" });
});

test("the_pending_pick_is_current_in_the_list", async () => {
  fakeClock();
  const both = await open({ setModel: "never" });
  await setModel(both.session, "sample-model-b");
  await setEffort(both.session, "high");
  await answerAndWait(both.agent, 1_000);
  expect(both.agent.sent()).toEqual(["ask setModel sample-model-b"]);
  expect(lists(both.events).length).toBeGreaterThan(0);
  expect(lists(both.events)[0]).toMatchObject({ current: "sample-model-b", effort: "high" });
  expect(lists(both.events).at(-1)).toMatchObject({ current: "sample-model-b", effort: "high" });

  const effortOnly = await open({ applyFlagSettings: "never" });
  await setEffort(effortOnly.session, "low");
  await answerAndWait(effortOnly.agent, 1_000);
  expect(effortOnly.agent.sent()).toEqual(['ask applyFlagSettings {"effortLevel":"low"}']);
  expect(lists(effortOnly.events).length).toBeGreaterThan(0);
  expect(lists(effortOnly.events)[0]).toMatchObject({ effort: "low" });
  expect(failures(both.events).concat(failures(effortOnly.events))).toEqual([]);
});

test("a_failed_pick_returns_the_applied_value", async () => {
  const read: ReadSettings = async () => ({ model: "sample-model-a", effort: null, mode: null });
  const { session, agent, events } = await open({ setModel: "reject" }, read);
  await setModel(session, "sample-model-b");
  agent.hookEnd();
  const notice = "Could not set the model: fake setModel refusal";
  await vi.waitFor(() => expect(notices(events)).toContain(notice));
  const at = events.findIndex(
    (e) => (e as { kind: string }).kind === "notice" && (e as { text?: string }).text === notice,
  );
  await vi.waitFor(() =>
    expect(lists(events.slice(at)).at(-1), "the list returns to the applied value").toMatchObject({
      current: "sample-model-a",
    }),
  );
  const first = lists(events)[0];
  expect(first, "the pending pick showed first").toMatchObject({ current: "sample-model-b" });
  expect(events.indexOf(first as unknown as AgentEvent)).toBeLessThan(at);
  expect(agent.sent()).toEqual(["ask setModel sample-model-b"]);
});
