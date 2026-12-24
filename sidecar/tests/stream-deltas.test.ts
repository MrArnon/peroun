import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { createClaudeBackend } from "../src/claude/backend.js";
import { createDeltaBuffer, DELTA_FLUSH_MS } from "../src/claude/deltas.js";
import type { AgentEvent } from "../src/protocol.js";

type Dict = Record<string, unknown>;

const delta = (text: string, index: number, thinking = false): AgentEvent =>
  thinking
    ? { kind: "textDelta", messageId: "m1", text, index, thinking: true }
    : { kind: "textDelta", messageId: "m1", text, index };

let emitted: AgentEvent[];

const buffer = () => createDeltaBuffer((e) => emitted.push(e));

beforeEach(() => {
  emitted = [];
  vi.useFakeTimers();
});

afterEach(() => {
  vi.useRealTimers();
});

test("deltas_coalesce_within_50ms", () => {
  expect(DELTA_FLUSH_MS).toBe(50);
  const b = buffer();
  b.push(delta("Hel", 0));
  vi.advanceTimersByTime(5);
  b.push(delta("lo, ", 0));
  vi.advanceTimersByTime(5);
  b.push(delta("world", 0));
  expect(emitted).toEqual([]);

  vi.advanceTimersByTime(39);
  expect(emitted).toEqual([]);

  vi.advanceTimersByTime(1);
  expect(emitted).toEqual([{ kind: "textDelta", messageId: "m1", text: "Hello, world", index: 0 }]);

  vi.advanceTimersByTime(200);
  expect(emitted).toHaveLength(1);
});

test("pending_delta_flushes_before_any_other_event", () => {
  const b = buffer();
  const message: AgentEvent = {
    kind: "assistantMessage",
    messageId: "m1",
    blocks: [{ type: "text", text: "Hi there" }],
    nextIndex: 1,
  };
  b.push(delta("Hi", 0));
  b.push(delta(" there", 0));
  b.push(message);
  expect(emitted).toEqual([
    { kind: "textDelta", messageId: "m1", text: "Hi there", index: 0 },
    message,
  ]);

  vi.advanceTimersByTime(200);
  expect(emitted).toHaveLength(2);
});

test("different_block_or_kind_splits", () => {
  const b = buffer();
  b.push(delta("a", 0));
  b.push(delta("b", 1));
  b.push(delta("c", 1, true));
  vi.advanceTimersByTime(DELTA_FLUSH_MS);
  expect(emitted).toEqual([
    { kind: "textDelta", messageId: "m1", text: "a", index: 0 },
    { kind: "textDelta", messageId: "m1", text: "b", index: 1 },
    { kind: "textDelta", messageId: "m1", text: "c", index: 1, thinking: true },
  ]);
  expect(emitted[0]).not.toHaveProperty("thinking");
  expect(emitted[1]).not.toHaveProperty("thinking");
});

test("flush_emits_what_is_held", () => {
  const b = buffer();
  b.push(delta("held", 0));
  expect(emitted).toEqual([]);
  b.flush();
  expect(emitted).toEqual([{ kind: "textDelta", messageId: "m1", text: "held", index: 0 }]);

  vi.advanceTimersByTime(200);
  expect(emitted).toHaveLength(1);

  b.flush();
  expect(emitted).toHaveLength(1);
});

type FakeQuery = {
  queryFn: (args: { prompt: AsyncIterable<unknown>; options: Dict }) => unknown;
  push: (m: unknown) => void;
  end: () => void;
};

const makeFakeQuery = (): FakeQuery => {
  const queue: unknown[] = [];
  let waiter: ((r: IteratorResult<unknown>) => void) | undefined;
  let done = false;

  const settle = () => {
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

  const prompts: unknown[] = [];
  const queryFn = ({ prompt }: { prompt: AsyncIterable<unknown>; options: Dict }) => {
    void (async () => {
      for await (const m of prompt) prompts.push(m);
    })().catch(() => {});
    return {
      [Symbol.asyncIterator]() {
        return {
          next: () =>
            new Promise<IteratorResult<unknown>>((resolve) => {
              waiter = resolve;
              settle();
            }),
          return: async () => ({ value: undefined, done: true as const }),
        };
      },
      interrupt: async () => {},
      setPermissionMode: async () => {},
      close: () => {},
    };
  };

  return {
    queryFn,
    push: (m) => {
      queue.push(m);
      settle();
    },
    end: () => {
      done = true;
      settle();
    },
  };
};

test("closed_flushes_pending_deltas", async () => {
  vi.useRealTimers();
  const fake = makeFakeQuery();
  const events: AgentEvent[] = [];
  const backend = createClaudeBackend(fake.queryFn as never);
  await backend.start(
    { sessionKey: "k1", cwd: "/tmp/work", claudePath: "/opt/claude/bin/claude" },
    (e) => events.push(e),
  );

  vi.useFakeTimers();
  fake.push({ type: "stream_event", event: { type: "message_start", message: { id: "m1" } } });
  fake.push({
    type: "stream_event",
    event: { type: "content_block_delta", index: 0, delta: { type: "text_delta", text: "Hi" } },
  });
  await vi.advanceTimersByTimeAsync(10);
  expect(events.filter((e) => e.kind === "textDelta")).toEqual([]);

  // Dropping the fake clock drops the flush timer, so only closing can release the delta.
  vi.useRealTimers();
  fake.end();
  await vi.waitFor(() => expect(events.map((e) => e.kind)).toContain("closed"));
  const kinds = events.map((e) => e.kind);
  const at = kinds.indexOf("textDelta");
  expect(at).toBeGreaterThanOrEqual(0);
  expect(at).toBeLessThan(kinds.indexOf("closed"));
  expect(events.filter((e) => e.kind === "textDelta")).toEqual([
    { kind: "textDelta", messageId: "m1", text: "Hi", index: 0 },
  ]);
});
