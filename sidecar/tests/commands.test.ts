import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { createClaudeBackend } from "../src/claude/backend.js";
import type { AgentEvent, StartParams } from "../src/protocol.js";

type Dict = Record<string, unknown>;
type Command = { name: string; description: string; argumentHint: string };

const baseParams: StartParams = {
  sessionKey: "k1",
  cwd: "/tmp/work",
  claudePath: "/opt/claude/bin/claude",
};

type Fake = {
  queryFn: (args: { prompt: AsyncIterable<unknown>; options: Dict }) => unknown;
  push: (m: unknown) => void;
  end: () => void;
  supported: Command[][];
  supportedCalls: () => number;
};

const makeFake = (): Fake => {
  const queue: unknown[] = [];
  let waiter: ((r: IteratorResult<unknown>) => void) | undefined;
  let done = false;
  let calls = 0;
  const supported: Command[][] = [];

  const flush = () => {
    if (!waiter) return;
    if (queue.length > 0) {
      const w = waiter;
      waiter = undefined;
      w({ value: queue.shift(), done: false });
    } else if (done) {
      const w = waiter;
      waiter = undefined;
      w({ value: undefined, done: true });
    }
  };

  const queryFn = ({ prompt }: { prompt: AsyncIterable<unknown>; options: Dict }) => {
    void (async () => {
      for await (const _ of prompt) {
        // drain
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
      close: () => {},
      supportedCommands: async () => {
        const list = supported[Math.min(calls, supported.length - 1)] ?? [];
        calls += 1;
        return list;
      },
    };
  };

  return {
    queryFn,
    push: (m) => {
      queue.push(m);
      flush();
    },
    end: () => {
      done = true;
      flush();
    },
    supported,
    supportedCalls: () => calls,
  };
};

const init = {
  type: "system",
  subtype: "init",
  session_id: "sess-1",
  model: "model-x",
  cwd: "/tmp/work",
  permissionMode: "default",
  mcp_servers: [],
  slash_commands: ["compact"],
};

let events: AgentEvent[];
let fake: Fake;

const commandEvents = () =>
  events.filter((e): e is Extract<AgentEvent, { kind: "commands" }> => e.kind === "commands");

beforeEach(() => {
  events = [];
  fake = makeFake();
});

afterEach(() => {
  fake.end();
});

test("commands_sent_on_open", async () => {
  const list: Command[] = [
    { name: "compact", description: "Summarize the conversation", argumentHint: "[focus]" },
    { name: "review", description: "Review a change", argumentHint: "" },
  ];
  fake.supported.push(list);
  const backend = createClaudeBackend(fake.queryFn as never);
  await backend.start(baseParams, (e) => events.push(e));

  await vi.waitFor(() => expect(commandEvents()).toHaveLength(1));
  expect(commandEvents()[0]).toEqual({ kind: "commands", commands: list });
  expect(events.some((e) => e.kind === "userPrompt")).toBe(false);
});

test("pushed_list_replaces", async () => {
  const first: Command[] = [
    { name: "compact", description: "Summarize the conversation", argumentHint: "[focus]" },
  ];
  const second: Command[] = [
    { name: "deploy-check", description: "Check a deployment", argumentHint: "<env>" },
    { name: "review", description: "Review a change", argumentHint: "" },
  ];
  fake.supported.push(first, second);
  const backend = createClaudeBackend(fake.queryFn as never);
  await backend.start(baseParams, (e) => events.push(e));
  await vi.waitFor(() => expect(commandEvents()).toHaveLength(1));
  expect(commandEvents()[0]?.commands).toEqual(first);

  fake.push(init);
  await vi.waitFor(() => expect(commandEvents()).toHaveLength(2));
  expect(commandEvents()[1]).toEqual({ kind: "commands", commands: second });
});
