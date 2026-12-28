import { afterEach, beforeEach, expect, test, vi } from "vitest";
import type { AgentSession } from "../src/backend.js";
import { createClaudeBackend } from "../src/claude/backend.js";
import { SETTINGS_LATE_MS } from "../src/claude/limits.js";
import type { ReadSettings } from "../src/claude/settings.js";
import type { AgentEvent, StartParams } from "../src/protocol.js";

type Dict = Record<string, unknown>;

const rows = [
  {
    value: "big",
    displayName: "Big",
    description: "",
    resolvedModel: "fake-big-1",
    supportedEffortLevels: ["low", "medium", "high"],
  },
  {
    value: "small",
    displayName: "Small",
    description: "",
    resolvedModel: "fake-small-1",
    supportedEffortLevels: ["low", "high"],
  },
];

// getSettings answers `delayMs` after it is asked, on the faked clock.
const makeAgent = (delayMs: number) => {
  const flags: unknown[] = [];
  const queryFn = () => ({
    [Symbol.asyncIterator]: () => ({
      next: () => new Promise<IteratorResult<unknown>>(() => {}),
      return: async () => ({ value: undefined, done: true as const }),
    }),
    interrupt: async () => {},
    setPermissionMode: async () => {},
    supportedModels: async () => rows,
    setModel: async () => {},
    applyFlagSettings: async (s: unknown) => {
      flags.push(s);
    },
    getSettings: () =>
      new Promise((resolve) =>
        setTimeout(() => resolve({ applied: { model: "fake-big-1", effort: "low" } }), delayMs),
      ),
    close: () => {},
  });
  return { queryFn, flags };
};

const params: StartParams = { sessionKey: "k1", cwd: "/tmp/work", claudePath: "/opt/fake-agent/x" };

const read: ReadSettings = async () => ({ model: "big", effort: null, mode: null });

const turns = async (n = 50) => {
  for (let i = 0; i < n; i++) await Promise.resolve();
};

const open = async (delayMs: number) => {
  const agent = makeAgent(delayMs);
  const events: AgentEvent[] = [];
  const session: AgentSession = await createClaudeBackend(
    agent.queryFn as never,
    async () => "2.1.400",
    read,
    {},
    "darwin",
  ).start(params, (e) => events.push(e));
  await turns();
  return { session, agent, events };
};

const shownEffort = (events: AgentEvent[]) =>
  (events.filter((e) => e.kind === "models").at(-1) as Dict | undefined)?.effort ?? null;

const advance = async (ms: number) => {
  await vi.advanceTimersByTimeAsync(ms);
  await turns();
};

beforeEach(() => {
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
});

afterEach(() => {
  vi.useRealTimers();
});

test("a_late_settings_answer_counts", async () => {
  const late = await open(5_000);
  await advance(4_000);
  expect(shownEffort(late.events)).not.toBe("low");
  await advance(2_000);
  expect(shownEffort(late.events)).toBe("low");
  expect(late.agent.flags).toEqual([]);

  const picked = await open(5_000);
  await advance(1_000);
  await (picked.session as unknown as { setEffort: (l: string) => Promise<unknown> }).setEffort(
    "high",
  );
  await turns();
  expect(shownEffort(picked.events)).toBe("high");
  await advance(5_000);
  expect(shownEffort(picked.events)).toBe("high");
  expect(picked.agent.flags).toEqual([{ effortLevel: "high" }]);
});

test("an_answer_past_the_late_limit_is_dropped", async () => {
  const atLimit = await open(SETTINGS_LATE_MS);
  await advance(SETTINGS_LATE_MS + 1_000);
  expect(shownEffort(atLimit.events)).toBe("low");

  const past = await open(SETTINGS_LATE_MS + 1);
  await advance(SETTINGS_LATE_MS + 1_000);
  expect(shownEffort(past.events)).not.toBe("low");
});
