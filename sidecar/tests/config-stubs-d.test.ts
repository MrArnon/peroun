// The stub of lane D; its first test author deletes this file.
import { expect, test } from "vitest";
import { NOT_AVAILABLE } from "../src/acp/types.js";
import { resolveConfig } from "../src/claude/config.js";
import { createMockBackend } from "../src/mock-backend.js";
import { createServer } from "../src/server.js";

type Msg = { id?: number; result?: unknown; error?: { code: number; message: string } };

const CWD = process.platform === "win32" ? "C:\\fake\\work" : "/tmp/fake-work";

test("config_resolve_answers_not_available_yet", async () => {
  const asked: unknown[] = [];
  const fakeResolve = async (opts: unknown) => {
    asked.push(opts);
    return {};
  };
  const refused = await resolveConfig(CWD, { resolve: fakeResolve, timeoutMs: 1_000 }).then(
    () => null,
    (e: unknown) => (e instanceof Error ? e.message : String(e)),
  );
  expect(refused).toBe(NOT_AVAILABLE);

  const lines: string[] = [];
  const config = {
    resolve: (cwd: string) => resolveConfig(cwd, { resolve: fakeResolve, platform: "linux" }),
  };
  const server = createServer(createMockBackend(), (l) => lines.push(l), {
    config,
  } as unknown as Parameters<typeof createServer>[2]);
  await server.handle(
    JSON.stringify({ jsonrpc: "2.0", id: 1, method: "config/resolve", params: { cwd: CWD } }),
  );
  const reply = lines.map((l) => JSON.parse(l) as Msg).find((m) => m.id === 1);
  expect(reply?.error?.code).toBe(-32000);
  expect(reply?.error?.message).toContain(NOT_AVAILABLE);
  expect(asked).toEqual([]);
});
