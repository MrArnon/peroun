import { beforeEach, expect, test } from "vitest";
import { createMockBackend, type MockBackend } from "../src/mock-backend.js";
import { createServer } from "../src/server.js";

let backend: MockBackend;
let lines: string[];
let server: ReturnType<typeof createServer>;

const call = async (id: number, params: unknown) => {
  await server.handle(JSON.stringify({ jsonrpc: "2.0", id, method: "session/start", params }));
  const found = lines.map((l) => JSON.parse(l)).find((m) => m.id === id);
  if (!found) throw new Error(`no reply for ${id}`);
  return found as { result?: unknown; error?: { code: number } };
};
const base = { sessionKey: "k1", cwd: "/tmp/work", claudePath: "/usr/bin/claude" };

beforeEach(() => {
  backend = createMockBackend();
  lines = [];
  server = createServer(backend, (l) => lines.push(l));
});

test("the_session_connection_reaches_the_backend", async () => {
  await call(1, { ...base, connection: "acct-fake-1" });
  expect(backend.started).toEqual([{ ...base, connection: "acct-fake-1" }]);
});

test("a_malformed_connection_is_refused", async () => {
  for (const [i, connection] of [5, "", "x".repeat(65), "../fake", "a b"].entries()) {
    const r = await call(10 + i, { ...base, sessionKey: `k${i}`, connection });
    expect(r.error?.code, String(connection)).toBe(-32602);
  }
  expect(backend.started).toEqual([]);
});
