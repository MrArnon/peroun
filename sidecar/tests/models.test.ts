import { afterEach, beforeEach, expect, test, vi } from "vitest";
import type { AgentSession } from "../src/backend.js";
import { createClaudeBackend } from "../src/claude/backend.js";
import type { AgentEvent, StartParams } from "../src/protocol.js";

type Dict = Record<string, unknown>;

const makeFake = () => {
  const queue: unknown[] = [];
  const calls: { name: string; arg: unknown }[] = [];
  let waiter: ((r: IteratorResult<unknown>) => void) | undefined;
  let done = false;
  const flush = () => {
    if (!waiter) return;
    const w = waiter;
    if (queue.length > 0) {
      waiter = undefined;
      w({ value: queue.shift(), done: false });
    } else if (done) {
      waiter = undefined;
      w({ value: undefined, done: true });
    }
  };
  const supported = [
    {
      value: "opus-test",
      displayName: "Opus Test",
      description: "Largest synthetic model",
      supportsEffort: true,
      supportedEffortLevels: ["low", "high"],
    },
    {
      value: "sonnet-test",
      displayName: "Sonnet Test",
      description: "Balanced synthetic model",
    },
  ];
  const queryFn = ({ prompt }: { prompt: AsyncIterable<unknown>; options: Dict }) => {
    void (async () => {
      for await (const _ of prompt) {
        /* drain */
      }
    })().catch(() => {});
    return {
      [Symbol.asyncIterator]() {
        return {
          next: () =>
            new Promise<IteratorResult<unknown>>((resolve) => {
              waiter = resolve;
              flush();
            }),
          return: async () => ({ value: undefined, done: true as const }),
        };
      },
      interrupt: async () => {},
      setPermissionMode: async () => {},
      supportedModels: async () => supported,
      setModel: async (m: string) => {
        calls.push({ name: "setModel", arg: m });
      },
      applyFlagSettings: async (s: unknown) => {
        calls.push({ name: "applyFlagSettings", arg: s });
      },
      close: () => {},
    };
  };
  return {
    queryFn,
    calls,
    push: (m: unknown) => {
      queue.push(m);
      flush();
    },
    end: () => {
      done = true;
      flush();
    },
  };
};

const params: StartParams = {
  sessionKey: "k1",
  cwd: "/tmp/work",
  claudePath: "/opt/claude/bin/claude",
};

const init = {
  type: "system",
  subtype: "init",
  session_id: "sess-7",
  model: "sonnet-test",
  cwd: "/tmp/work",
  permissionMode: "default",
  mcp_servers: [],
  slash_commands: [],
};

let events: AgentEvent[];
let fake: ReturnType<typeof makeFake>;

const begin = async (): Promise<AgentSession> => {
  const backend = createClaudeBackend(fake.queryFn as never);
  return backend.start(params, (e) => events.push(e));
};

const modelsEvents = () => events.filter((e) => (e as { kind: string }).kind === "models");

beforeEach(() => {
  events = [];
  fake = makeFake();
});

afterEach(() => {
  fake.end();
});

test("models_event_lists_agent_models", async () => {
  await begin();
  fake.push(init);
  await vi.waitFor(() => expect(modelsEvents().at(-1)).toMatchObject({ current: "sonnet-test" }));
  expect(modelsEvents().at(-1)).toEqual({
    kind: "models",
    models: [
      {
        value: "opus-test",
        displayName: "Opus Test",
        description: "Largest synthetic model",
        effortLevels: ["low", "high"],
      },
      {
        value: "sonnet-test",
        displayName: "Sonnet Test",
        description: "Balanced synthetic model",
        effortLevels: [],
      },
    ],
    current: "sonnet-test",
    effort: null,
  });
});

test("set_model_is_forwarded_to_the_agent", async () => {
  const session = (await begin()) as AgentSession & {
    setModel: (m: string) => Promise<void>;
  };
  fake.push(init);
  await vi.waitFor(() => expect(modelsEvents()).toHaveLength(1));
  await session.setModel("opus-test");
  expect(fake.calls).toContainEqual({ name: "setModel", arg: "opus-test" });
});

test("set_effort_is_forwarded_as_effort_level_flag", async () => {
  const session = (await begin()) as AgentSession & {
    setEffort: (l: string) => Promise<void>;
  };
  fake.push(init);
  await vi.waitFor(() => expect(modelsEvents()).toHaveLength(1));
  await session.setEffort("high");
  expect(fake.calls).toContainEqual({
    name: "applyFlagSettings",
    arg: { effortLevel: "high" },
  });
});
