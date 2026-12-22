import { beforeEach, expect, test } from "vitest";
import { createMockBackend, type MockBackend } from "../src/mock-backend.js";
import type { AgentEvent } from "../src/protocol.js";
import { createServer } from "../src/server.js";

type Msg = {
  jsonrpc?: string;
  id?: number;
  result?: any;
  error?: { code: number; message: string };
  method?: string;
  params?: any;
};

let backend: MockBackend;
let lines: string[];
let server: ReturnType<typeof createServer>;

const out = (): Msg[] => lines.map((l) => JSON.parse(l) as Msg);
const events = (): Msg[] => out().filter((m) => m.method === "session/event");
const reply = (id: number): Msg => {
  const found = out().find((m) => m.id === id);
  if (!found) throw new Error(`no reply for ${id}`);
  return found;
};
const call = async (id: number, method: string, params: unknown) => {
  await server.handle(JSON.stringify({ jsonrpc: "2.0", id, method, params }));
  return reply(id);
};
const startParams = { sessionKey: "k1", cwd: "/tmp/work", claudePath: "/usr/bin/claude" };

beforeEach(() => {
  backend = createMockBackend();
  lines = [];
  server = createServer(backend, (l) => lines.push(l));
});

test("initialize_reports_protocol", async () => {
  const r = await call(1, "initialize", {});
  expect(r).toEqual({
    jsonrpc: "2.0",
    id: 1,
    result: { protocolVersion: 1, backends: ["claude"] },
  });
});

test("unknown_method_error", async () => {
  const r = await call(2, "session/nope", {});
  expect(r.jsonrpc).toBe("2.0");
  expect(r.result).toBeUndefined();
  expect(r.error?.code).toBe(-32601);
});

test("bad_params_error", async () => {
  const r = await call(3, "session/start", { sessionKey: "k1" });
  expect(r.error?.code).toBe(-32602);
  expect(backend.started).toEqual([]);

  const p = await call(4, "session/prompt", { text: 5 });
  expect(p.error?.code).toBe(-32602);
});

test("start_prompt_events_flow", async () => {
  const started = await call(1, "session/start", startParams);
  expect(started).toEqual({ jsonrpc: "2.0", id: 1, result: { sessionKey: "k1" } });
  expect(backend.started).toEqual([startParams]);
  expect(backend.sessions).toHaveLength(1);

  const prompted = await call(2, "session/prompt", { sessionKey: "k1", text: "hello" });
  expect(prompted).toEqual({ jsonrpc: "2.0", id: 2, result: {} });
  expect(backend.sessions[0]?.prompts).toEqual(["hello"]);

  const event: AgentEvent = { kind: "textDelta", messageId: "m1", text: "hi" };
  backend.sessions[0]?.emit(event);
  expect(events()).toContainEqual({
    jsonrpc: "2.0",
    method: "session/event",
    params: { sessionKey: "k1", event },
  });
});

test("respond_routes_to_session", async () => {
  await call(1, "session/start", startParams);
  const response = { kind: "permission", decision: "allowOnce" } as const;
  const r = await call(2, "session/respond", { sessionKey: "k1", requestId: "req-1", response });
  expect(r).toEqual({ jsonrpc: "2.0", id: 2, result: {} });
  expect(backend.sessions[0]?.responses).toEqual([{ requestId: "req-1", response }]);
});

test("close_emits_closed", async () => {
  await call(1, "session/start", startParams);
  const r = await call(2, "session/close", { sessionKey: "k1" });
  expect(r).toEqual({ jsonrpc: "2.0", id: 2, result: {} });
  expect(backend.sessions[0]?.closed).toBe(true);
  const closed = events().filter((m) => m.params?.event?.kind === "closed");
  expect(closed).toHaveLength(1);
  expect(closed[0]?.params.sessionKey).toBe("k1");
  expect(typeof closed[0]?.params.event.reason).toBe("string");
});

test("unknown_session_key_error", async () => {
  const r = await call(1, "session/prompt", { sessionKey: "missing", text: "x" });
  expect(r.error?.code).toBe(-32602);
  const c = await call(2, "session/close", { sessionKey: "missing" });
  expect(c.error?.code).toBe(-32602);
});
