import { expect, test } from "vitest";
import { createMockBackend } from "../src/mock-backend.js";
import { createServer } from "../src/server.js";

const WORK = process.platform === "win32" ? "C:\\fake-work" : "/tmp/fake-work";
const PROGRAM =
  process.platform === "win32" ? "C:\\fake-agent\\fake-agent.exe" : "/opt/fake-agent/fake-agent";

type Reply = { id: number; result?: unknown; error?: { code: number; message: string } };

function open() {
  const lines: string[] = [];
  const server = createServer(createMockBackend(), (l) => lines.push(l));
  let next = 1;
  return async (method: string, extra: Record<string, unknown> = {}): Promise<Reply> => {
    const id = next++;
    const params = {
      agent: { program: PROGRAM, args: [], name: "fake-agent" },
      cwd: WORK,
      ...extra,
    };
    await server.handle(JSON.stringify({ jsonrpc: "2.0", id, method, params }));
    const reply = lines.map((l) => JSON.parse(l) as Reply).find((m) => m.id === id);
    if (!reply) throw new Error(`${method} got no reply`);
    return reply;
  };
}

test("account_requests_answer_their_stubs", async () => {
  const call = open();
  expect(await call("agent/authStatus")).toMatchObject({
    result: { state: "notDeclared", account: null },
  });
  const signIn = await call("agent/signIn", { methodId: "fake-login" });
  expect(signIn.result).toBeUndefined();
  expect(signIn.error?.code).not.toBe(-32601);
  expect(signIn.error?.message ?? "").toMatch(/not available/i);
  expect(await call("agent/logout")).toMatchObject({ result: { supported: false } });
});
