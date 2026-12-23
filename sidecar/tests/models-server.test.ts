import { beforeEach, expect, test } from "vitest";
import { createMockBackend, type MockBackend } from "../src/mock-backend.js";
import { createServer } from "../src/server.js";

type Msg = { id?: number; error?: { code: number; message: string } };

let backend: MockBackend;
let lines: string[];
let server: ReturnType<typeof createServer>;

const call = async (id: number, method: string, params: unknown): Promise<Msg> => {
  await server.handle(JSON.stringify({ jsonrpc: "2.0", id, method, params }));
  const found = lines.map((l) => JSON.parse(l) as Msg).find((m) => m.id === id);
  if (!found) throw new Error(`no reply for ${id}`);
  return found;
};

beforeEach(async () => {
  backend = createMockBackend();
  lines = [];
  server = createServer(backend, (l) => lines.push(l));
  await call(1, "session/start", { sessionKey: "k1", cwd: "/tmp/work", claudePath: "/x" });
});

test("set_model_and_effort_reach_the_session", async () => {
  expect((await call(2, "session/setModel", { sessionKey: "k1", model: "m-test" })).error).toBe(
    undefined,
  );
  expect((await call(3, "session/setEffort", { sessionKey: "k1", level: "high" })).error).toBe(
    undefined,
  );
  expect(backend.sessions[0]?.models).toEqual(["m-test"]);
  expect(backend.sessions[0]?.efforts).toEqual(["high"]);
});

test("malformed_models_and_levels_are_refused", async () => {
  for (const [id, method, params] of [
    [2, "session/setModel", { sessionKey: "k1", model: "two words" }],
    [3, "session/setModel", { sessionKey: "k1", model: "" }],
    [4, "session/setModel", { sessionKey: "k1", model: 7 }],
    [5, "session/setEffort", { sessionKey: "k1", level: "huge" }],
  ] as const) {
    expect((await call(id, method, params)).error?.code).toBe(-32602);
  }
  expect(backend.sessions[0]?.models).toEqual([]);
  expect(backend.sessions[0]?.efforts).toEqual([]);
});
