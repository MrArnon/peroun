import { afterEach, beforeEach, expect, test, vi } from "vitest";
import type { AgentSession } from "../src/backend.js";
import { createClaudeBackend } from "../src/claude/backend.js";
import type { AgentEvent, StartParams } from "../src/protocol.js";

type Dict = Record<string, unknown>;

const baseParams: StartParams = {
  sessionKey: "k1",
  cwd: "/tmp/work",
  claudePath: "/opt/claude/bin/claude",
};

type Fake = {
  queryFn: (args: { prompt: AsyncIterable<unknown>; options: Dict }) => unknown;
  push: (m: unknown) => void;
  end: () => void;
};

const makeFake = (supportedCommands?: () => Promise<unknown[]>): Fake => {
  const queue: unknown[] = [];
  let waiter: ((r: IteratorResult<unknown>) => void) | undefined;
  let done = false;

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
      ...(supportedCommands ? { supportedCommands } : {}),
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
  };
};

const deferred = () => {
  let resolve: (v: unknown[]) => void = () => {};
  const promise = new Promise<unknown[]>((r) => {
    resolve = r;
  });
  return { promise, resolve };
};

const changed = (commands: unknown) => ({
  type: "system",
  subtype: "commands_changed",
  commands,
  uuid: "u-1",
  session_id: "sess-1",
});

const settle = () => new Promise((r) => setTimeout(r, 20));

let events: AgentEvent[];
let fake: Fake | undefined;

const commandEvents = () =>
  events.filter((e): e is Extract<AgentEvent, { kind: "commands" }> => e.kind === "commands");

const open = async (f: Fake): Promise<AgentSession> => {
  fake = f;
  const backend = createClaudeBackend(f.queryFn as never);
  return backend.start(baseParams, (e) => events.push(e));
};

beforeEach(() => {
  events = [];
  fake = undefined;
});

afterEach(() => {
  fake?.end();
  vi.restoreAllMocks();
});

test("pushed_commands_changed_becomes_a_commands_event", async () => {
  const f = makeFake();
  await open(f);
  f.push(
    changed([
      { name: "compact", description: "Summarize the conversation", argumentHint: "[focus]" },
      { name: "review", description: "Review a change" },
    ]),
  );
  await vi.waitFor(() => expect(commandEvents()).toHaveLength(1));
  expect(commandEvents()[0]).toEqual({
    kind: "commands",
    commands: [
      { name: "compact", description: "Summarize the conversation", argumentHint: "[focus]" },
      { name: "review", description: "Review a change", argumentHint: "" },
    ],
  });
});

test("commands_changed_without_a_list_is_other", async () => {
  const f = makeFake();
  await open(f);
  f.push(changed(undefined));
  await vi.waitFor(() =>
    expect(events).toContainEqual({ kind: "other", type: "system/commands_changed" }),
  );
  expect(commandEvents()).toHaveLength(0);
});

test("duplicate_names_keep_the_builtin_row_in_place", async () => {
  const f = makeFake();
  await open(f);
  f.push(
    changed([
      { name: "usage", description: "A user command", argumentHint: "" },
      { name: "review", description: "Review a change", argumentHint: "" },
      { name: "usage", description: "Show usage", argumentHint: "", builtin: true },
      { name: "review", description: "A second review", argumentHint: "<file>" },
    ]),
  );
  await vi.waitFor(() => expect(commandEvents()).toHaveLength(1));
  expect(commandEvents()[0]?.commands).toEqual([
    { name: "usage", description: "Show usage", argumentHint: "" },
    { name: "review", description: "Review a change", argumentHint: "" },
  ]);
});

test("answer_pending_when_a_push_arrives_is_dropped", async () => {
  const pending = deferred();
  const f = makeFake(() => pending.promise);
  await open(f);
  f.push(changed([{ name: "deploy-check", description: "Check a deployment", argumentHint: "" }]));
  await vi.waitFor(() => expect(commandEvents()).toHaveLength(1));

  pending.resolve([{ name: "compact", description: "Old list", argumentHint: "" }]);
  await settle();
  expect(commandEvents()).toHaveLength(1);
  expect(commandEvents()[0]?.commands[0]?.name).toBe("deploy-check");
});

test("failure_writes_the_error_name_only", async () => {
  const secret = "sk-sentinel-0123456789";
  const err = new Error(`listing failed with ${secret}`);
  err.name = "ListingError";
  const log = vi.spyOn(console, "error").mockImplementation(() => {});
  const f = makeFake(() => Promise.reject(err));
  await open(f);

  await vi.waitFor(() => expect(log).toHaveBeenCalledTimes(1));
  await settle();
  expect(log).toHaveBeenCalledTimes(1);
  const line = log.mock.calls[0]?.map(String).join(" ") ?? "";
  expect(line).toContain("ListingError");
  expect(line).not.toContain(secret);
  expect(line).not.toContain("listing failed");
  expect(commandEvents()).toHaveLength(0);
  expect(events.some((e) => e.kind === "error")).toBe(false);
});

test("answer_after_close_emits_nothing", async () => {
  const pending = deferred();
  const log = vi.spyOn(console, "error").mockImplementation(() => {});
  const f = makeFake(() => pending.promise);
  const session = await open(f);
  await session.close();
  expect(events).toContainEqual({ kind: "closed", reason: "closed by user" });

  pending.resolve([{ name: "compact", description: "Too late", argumentHint: "" }]);
  await settle();
  expect(commandEvents()).toHaveLength(0);
  expect(log).not.toHaveBeenCalled();
});
