import { EventEmitter } from "node:events";
import { expect, test } from "vitest";
import type { AgentBackend, AgentSession } from "../src/backend.js";
import { createMockBackend } from "../src/mock-backend.js";
import { createLineDecoder, MAX_LINE_LENGTH } from "../src/protocol.js";
import { createServer } from "../src/server.js";
import { runStdio } from "../src/stdio.js";

type Msg = {
  id?: number;
  error?: { code: number };
  result?: unknown;
  method?: string;
  params?: { event?: { kind?: string } };
};

const start = (id: number, key = "k") =>
  JSON.stringify({
    jsonrpc: "2.0",
    id,
    method: "session/start",
    params: { sessionKey: key, cwd: "/w", claudePath: "/c" },
  });
const call = (id: number, method: string, params: unknown) =>
  JSON.stringify({ jsonrpc: "2.0", id, method, params });

const deferred = <T = void>() => {
  let resolve!: (v: T) => void;
  const promise = new Promise<T>((r) => {
    resolve = r;
  });
  return { promise, resolve };
};

const stubSession = (over: Partial<AgentSession> = {}): AgentSession => ({
  prompt: async () => {},
  interrupt: async () => {},
  setMode: async () => {},
  respond: () => {},
  close: async () => {},
  ...over,
});

test("concurrent_same_key_start_is_rejected", async () => {
  const gate = deferred();
  const backend: AgentBackend = {
    start: async () => {
      await gate.promise;
      return stubSession();
    },
  };
  const lines: string[] = [];
  const server = createServer(backend, (l) => lines.push(l));
  const first = server.handle(start(1));
  const second = server.handle(start(2));
  await second;
  gate.resolve();
  await first;
  const out = lines.map((l) => JSON.parse(l) as Msg);
  expect(out.find((m) => m.id === 2)?.error?.code).toBe(-32602);
  expect(out.find((m) => m.id === 1)?.result).toEqual({ sessionKey: "k" });
});

test("failed_start_releases_key", async () => {
  let fail = true;
  const backend: AgentBackend = {
    start: async () => {
      if (fail) throw new Error("boom");
      return stubSession();
    },
  };
  const lines: string[] = [];
  const server = createServer(backend, (l) => lines.push(l));
  await server.handle(start(1));
  fail = false;
  await server.handle(start(2));
  const out = lines.map((l) => JSON.parse(l) as Msg);
  expect(out.find((m) => m.id === 1)?.error?.code).toBe(-32000);
  expect(out.find((m) => m.id === 2)?.result).toEqual({ sessionKey: "k" });
});

test("no_event_after_closed", async () => {
  const backend = createMockBackend();
  const lines: string[] = [];
  const server = createServer(backend, (l) => lines.push(l));
  await server.handle(start(1));
  await server.handle(call(2, "session/close", { sessionKey: "k" }));
  const before = lines.length;
  backend.sessions[0]?.emit({ kind: "notice", text: "late" });
  expect(lines).toHaveLength(before);
});

test("closed_emitted_when_close_rejects", async () => {
  const backend: AgentBackend = {
    start: async () =>
      stubSession({
        close: async () => {
          throw new Error("close failed");
        },
      }),
  };
  const lines: string[] = [];
  const server = createServer(backend, (l) => lines.push(l));
  await server.handle(start(1));
  await server.handle(call(2, "session/close", { sessionKey: "k" }));
  const out = lines.map((l) => JSON.parse(l) as Msg);
  expect(out.find((m) => m.id === 2)?.error?.code).toBe(-32000);
  expect(out.filter((m) => m.params?.event?.kind === "closed")).toHaveLength(1);
});

test("close_all_survives_throwing_close", async () => {
  let closed = 0;
  const backend: AgentBackend = {
    start: async (p) =>
      stubSession({
        close: async () => {
          closed += 1;
          if (p.sessionKey === "a") throw new Error("close failed");
        },
      }),
  };
  const lines: string[] = [];
  const server = createServer(backend, (l) => lines.push(l));
  await server.handle(start(1, "a"));
  await server.handle(start(2, "b"));
  await expect(server.closeAll()).resolves.toBeUndefined();
  expect(closed).toBe(2);
  const kinds = lines.map((l) => (JSON.parse(l) as Msg).params?.event?.kind);
  expect(kinds.filter((k) => k === "closed")).toHaveLength(2);
});

test("stdin_end_waits_for_slow_request", async () => {
  const gate = deferred();
  const backend: AgentBackend = {
    start: async () =>
      stubSession({
        prompt: async () => {
          await gate.promise;
        },
      }),
  };
  const input = Object.assign(new EventEmitter(), { setEncoding() {} });
  const output = Object.assign(new EventEmitter(), {
    lines: [] as string[],
    write(line: string, cb?: () => void) {
      if (line) this.lines.push(line);
      cb?.();
      return true;
    },
  });
  const exits: number[] = [];
  const done = runStdio(input as never, output as never, backend, {
    exit: (c) => exits.push(c),
    log: () => {},
  });
  input.emit("data", `${start(1)}\n`);
  await new Promise((r) => setTimeout(r, 0));
  input.emit("data", `${call(2, "session/prompt", { sessionKey: "k", text: "x" })}\n`);
  input.emit("end");
  await new Promise((r) => setTimeout(r, 10));
  expect(exits).toEqual([]);
  gate.resolve();
  await done;
  expect(exits).toEqual([0]);
  const out = output.lines.map((l) => JSON.parse(l) as Msg);
  expect(out.find((m) => m.id === 2)?.result).toEqual({});
});

test("huge_chunk_with_newline_hits_cap", () => {
  const errors: string[] = [];
  const messages: unknown[] = [];
  const feed = createLineDecoder(
    (m) => messages.push(m),
    (l) => errors.push(l),
  );
  feed(`${"x".repeat(MAX_LINE_LENGTH + 1)}\n{"a":1}\n`);
  expect(errors).toEqual(["line too long"]);
  expect(messages).toEqual([{ a: 1 }]);
});
