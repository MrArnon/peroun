import { expect, test } from "vitest";
import { createClaudeBackend } from "../src/claude/backend.js";
import { createMockBackend } from "../src/mock-backend.js";
import type { StartParams } from "../src/protocol.js";
import { createServer } from "../src/server.js";

function capture() {
  let options: Record<string, unknown> = {};
  const queryFn = ({ options: o }: { prompt: AsyncIterable<unknown>; options: object }) => {
    options = o as Record<string, unknown>;
    return {
      [Symbol.asyncIterator]: () => ({ next: () => new Promise<never>(() => {}) }),
      interrupt: async () => {},
      setPermissionMode: async () => {},
      close: () => {},
    };
  };
  return { queryFn, env: () => options.env as Record<string, string | undefined> };
}

const params = (extra: Partial<StartParams>): StartParams => ({
  sessionKey: "k",
  cwd: "/tmp",
  claudePath: "/bin/claude",
  ...extra,
});

async function envFor(extra: Partial<StartParams>) {
  const saved = { ...process.env };
  process.env.ANTHROPIC_API_KEY = "dummy-key";
  process.env.ANTHROPIC_AUTH_TOKEN = "dummy-token";
  try {
    const cap = capture();
    const s = await createClaudeBackend(cap.queryFn as never).start(params(extra), () => {});
    const env = cap.env();
    s.close();
    return env;
  } finally {
    for (const k of Object.keys(process.env)) if (!(k in saved)) delete process.env[k];
    for (const [k, v] of Object.entries(saved)) process.env[k] = v;
  }
}

test("strip_auth_env_drops_inherited_credentials", async () => {
  const env = await envFor({ stripAuthEnv: true });
  expect(env).not.toHaveProperty("ANTHROPIC_API_KEY");
  expect(env).not.toHaveProperty("ANTHROPIC_AUTH_TOKEN");
});

test("without_flag_credentials_are_inherited", async () => {
  const env = await envFor({});
  expect(env.ANTHROPIC_API_KEY).toBe("dummy-key");
  expect(env.ANTHROPIC_AUTH_TOKEN).toBe("dummy-token");
});

test("start_rejects_non_boolean_strip_auth_env", async () => {
  const lines: string[] = [];
  const server = createServer(createMockBackend(), (l) => lines.push(l));
  const send = async (id: number, stripAuthEnv: unknown) => {
    await server.handle(
      JSON.stringify({
        jsonrpc: "2.0",
        id,
        method: "session/start",
        params: { sessionKey: `k${id}`, cwd: "/tmp", claudePath: "/bin/claude", stripAuthEnv },
      }),
    );
    return lines.map((l) => JSON.parse(l)).find((m) => m.id === id);
  };
  expect((await send(1, "yes")).error).toBeDefined();
  expect((await send(2, true)).error).toBeUndefined();
});
