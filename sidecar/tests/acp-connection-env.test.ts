import { EventEmitter } from "node:events";
import { mkdtempSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { PassThrough, Writable } from "node:stream";
import { fileURLToPath } from "node:url";
import { afterAll, afterEach, expect, test, vi } from "vitest";
import { createAcpBackend } from "../src/acp/backend.js";
import { type AgentConnection, openAgent, type SpawnFn } from "../src/acp/connection.js";
import { agentEnv } from "../src/acp/limits.js";
import type { AgentBackend, AgentSession } from "../src/backend.js";
import { createMockBackend } from "../src/mock-backend.js";
import type { StartParams } from "../src/protocol.js";
import { createServer } from "../src/server.js";

const FAKE = fileURLToPath(new URL("../../fixtures/acp/fake-agent.mjs", import.meta.url));
const WIN = process.platform === "win32";
const INVALID_PARAMS = -32602;
const dir = mkdtempSync(join(tmpdir(), "peroun-acp-connection-env-"));

const open: AgentConnection[] = [];
const closers: (() => Promise<unknown>)[] = [];
afterEach(async () => {
  await Promise.all(open.splice(0).map((c) => c.stop()));
  await Promise.all(closers.splice(0).map((close) => close().catch(() => {})));
});
afterAll(() => rmSync(dir, { recursive: true, force: true }));

let nextPid = 2_110_000_000;
class Child extends EventEmitter {
  readonly pid = nextPid++;
  readonly stdout = new PassThrough();
  readonly stderr = new PassThrough();
  readonly stdin = new Writable({ write: (_chunk, _enc, cb) => cb() });
  constructor() {
    super();
    this.stdin.on("finish", () => setImmediate(() => this.exit()));
    for (const s of [this.stdin, this.stdout, this.stderr]) s.on("error", () => {});
  }
  kill() {
    setImmediate(() => this.exit());
    return true;
  }
  exit() {
    if (this.listenerCount("exit") === 0) return;
    this.emit("exit", 0, null);
    this.removeAllListeners("exit");
    this.stdout.end();
    this.stderr.end();
    setImmediate(() => this.emit("close", 0, null));
  }
}

type Env = Record<string, string | undefined>;

// The environment the spawn was given, whatever position its options take.
const spawned = (launch: Record<string, unknown>, start: Env, platform = "linux"): Env => {
  const seen: Env[] = [];
  const spawn = ((_file: string, ...rest: unknown[]) => {
    const options = rest.find((r) => r !== null && typeof r === "object" && !Array.isArray(r)) as
      | { env?: Env }
      | undefined;
    seen.push({ ...(options?.env ?? {}) });
    return new Child();
  }) as unknown as SpawnFn;
  const program = platform === "win32" ? "C:\\fake-agent\\fake-agent.exe" : "/tmp/alpha/not-real";
  const agent = { program, args: [], name: "fake", ...launch };
  const conn = openAgent(
    agent as never,
    "/tmp",
    start as NodeJS.ProcessEnv,
    {
      timeouts: { stopStep: 100 },
      spawn,
      platform,
    } as never,
  );
  open.push(conn);
  expect(seen, "one spawn").toHaveLength(1);
  return seen[0] as Env;
};

const OWNER: Env = {
  PATH: WIN ? "C:\\fake\\bin" : "/usr/bin",
  OPENAI_API_KEY: "sk-FAKE-owner-0000",
  CODEX_API_KEY: "FAKE-owner-codex",
  KIMI_MODEL_NAME: "fake-owner-model",
  KIMI_MODEL_TEMPERATURE: "0.5",
  KIMI_MODELS_LIST: "fake-kept",
  FAKE_BOTH: "owner",
  FAKE_KEPT: "kept",
  PEROUN_AGENT_ENV_NODE_OPTIONS: "--fake-option",
};

test("no_env_keeps_todays_environment", () => {
  const start = { ...OWNER };
  const today = agentEnv(start as NodeJS.ProcessEnv);
  expect(spawned({}, start)).toEqual(today);
  expect(spawned({ env: {}, unset: [], unsetPrefixes: [] }, start)).toEqual(today);
  expect(start, "the start environment is not changed").toEqual(OWNER);
});

const removedThenSet = (start: Env, unset: string[], prefixes: string[], env: Env): Env => {
  const out: Env = { ...agentEnv(start as NodeJS.ProcessEnv) };
  for (const name of Object.keys(out)) {
    if (unset.includes(name) || prefixes.some((p) => name.startsWith(p))) delete out[name];
  }
  return { ...out, ...env };
};

test("unset_names_and_prefixes_are_removed_then_env_set", () => {
  const start = { ...OWNER };
  const env = { CODEX_HOME: "/tmp/fake-connection-a", FAKE_BOTH: "set" };
  const unset = ["OPENAI_API_KEY", "CODEX_API_KEY", "FAKE_BOTH", "NODE_OPTIONS"];
  const unsetPrefixes = ["KIMI_MODEL_"];
  const got = spawned({ env, unset, unsetPrefixes }, start);
  expect(got).toEqual(removedThenSet(start, unset, unsetPrefixes, env));
  for (const gone of ["OPENAI_API_KEY", "CODEX_API_KEY", "NODE_OPTIONS"]) {
    expect(got, gone).not.toHaveProperty(gone);
  }
  expect(got).not.toHaveProperty("KIMI_MODEL_NAME");
  expect(got).not.toHaveProperty("KIMI_MODEL_TEMPERATURE");
  expect(got.KIMI_MODELS_LIST, "a name the prefix does not begin").toBe("fake-kept");
  expect(got.FAKE_BOTH, "set after the removal").toBe("set");
  expect(got.CODEX_HOME).toBe("/tmp/fake-connection-a");
  expect(got.FAKE_KEPT).toBe("kept");
  expect(got.PEROUN_SESSION).toBe("1");
  expect(start).toEqual(OWNER);

  const lower = spawned(
    { unset: ["openai_api_key"], unsetPrefixes: ["kimi_model_"] },
    start,
    WIN ? "win32" : "linux",
  );
  if (WIN) {
    expect(lower, "names match in any case on Windows").not.toHaveProperty("OPENAI_API_KEY");
    expect(lower).not.toHaveProperty("KIMI_MODEL_NAME");
  } else {
    expect(lower.OPENAI_API_KEY, "names match exactly elsewhere").toBe("sk-FAKE-owner-0000");
    expect(lower.KIMI_MODEL_NAME).toBe("fake-owner-model");
  }
});

const LAUNCH = {
  program: WIN ? "C:\\fake-agent\\fake-agent.exe" : "/opt/fake-agent/bin/fake-agent",
  args: ["--fake-acp"],
  name: "fake-agent --fake-acp",
};

type Msg = { id?: number; result?: unknown; error?: { code: number; message: string } };

const recording = () => {
  const starts: StartParams[] = [];
  const session: AgentSession = {
    prompt: async () => {},
    interrupt: async () => {},
    setMode: async () => {},
    respond: () => {},
    close: async () => {},
  };
  const acp: AgentBackend = {
    start: async (p) => {
      starts.push(p);
      return session;
    },
  };
  const lines: string[] = [];
  const server = createServer(createMockBackend(), (l) => lines.push(l), { acp });
  let next = 1;
  const start = async (agent: Record<string, unknown>) => {
    const id = next++;
    const params = { sessionKey: `k-fake-${id}`, cwd: dir, agent: { ...LAUNCH, ...agent } };
    await server.handle(JSON.stringify({ jsonrpc: "2.0", id, method: "session/start", params }));
    const found = lines.map((l) => JSON.parse(l) as Msg).find((m) => m.id === id);
    if (!found) throw new Error("no reply for session/start");
    return found;
  };
  return { starts, start };
};

const names = (n: number, at = 0) => Array.from({ length: n }, (_, i) => `FAKE_NAME_${at + i}`);

const many = (n: number) => Object.fromEntries(names(n).map((k) => [k, "fake"]));

const REFUSED: [string, Record<string, unknown>][] = [
  ["65 variables", { env: many(65) }],
  ["a name starting with a digit", { env: { "1FAKE": "x" } }],
  ["a name with a dash", { env: { "FAKE-NAME": "x" } }],
  ["a name with a space", { env: { "FAKE NAME": "x" } }],
  ["an empty name", { env: { "": "x" } }],
  ["a name of 257 characters", { env: { [`F${"A".repeat(256)}`]: "x" } }],
  ["a value over 32 KiB", { env: { FAKE_BIG: "x".repeat(32 * 1024 + 1) } }],
  ["a value with NUL", { env: { FAKE_NUL: "a\u0000b" } }],
  ["a value with a line feed", { env: { FAKE_LF: "a\nb" } }],
  ["a value with a carriage return", { env: { FAKE_CR: "a\rb" } }],
  ["a value that is not a string", { env: { FAKE_NUMBER: 1 } }],
  ["env as a list", { env: ["FAKE=1"] }],
  ["257 names to unset", { unset: names(257) }],
  ["257 names and prefixes together", { unset: names(200), unsetPrefixes: names(57, 200) }],
  ["a bad name to unset", { unset: ["FAKE-NAME"] }],
  ["unset as a string", { unset: "FAKE_NAME" }],
  ["a name to unset that is not a string", { unset: [7] }],
  ["an empty prefix", { unsetPrefixes: [""] }],
  ["a bad prefix", { unsetPrefixes: ["KIMI-"] }],
  ["a connection with a space", { connection: "fake id" }],
  ["a connection with a dot", { connection: "fake.id" }],
  ["a connection with a slash", { connection: "fake/../id" }],
  ["a connection of 65 characters", { connection: "a".repeat(65) }],
  ["an empty connection", { connection: "" }],
  ["a connection that is not a string", { connection: 5 }],
];

test("a_hostile_env_is_refused", async () => {
  const h = recording();
  for (const [what, extra] of REFUSED) {
    const reply = await h.start(extra);
    expect(reply.error?.code, what).toBe(INVALID_PARAMS);
    expect(h.starts, what).toHaveLength(0);
  }

  const edge = {
    env: { ...many(63), [`F${"A".repeat(255)}`]: "y".repeat(32 * 1024) },
    unset: names(200, 1000),
    unsetPrefixes: names(56, 2000).map((n) => `${n}_`),
    connection: "a".repeat(64),
  };
  const reply = await h.start(edge);
  expect(reply.error, "each limit's largest value is taken").toBeUndefined();
  expect(h.starts).toHaveLength(1);
  const agent = (h.starts[0] as unknown as { agent: Record<string, unknown> }).agent;
  expect(agent.env).toEqual(edge.env);
  expect(agent.unset).toEqual(edge.unset);
  expect(agent.unsetPrefixes).toEqual(edge.unsetPrefixes);
  expect(agent.connection).toBe(edge.connection);

  const plain = await h.start({ connection: "agent-fake_1" });
  expect(plain.error).toBeUndefined();
  const second = (h.starts[1] as unknown as { agent: Record<string, unknown> }).agent;
  expect(second.connection).toBe("agent-fake_1");
  for (const absent of ["env", "unset", "unsetPrefixes"]) {
    expect(second[absent], absent).toBeUndefined();
  }
});

const quietEnv = (): Env => {
  const env: Env = { PATH: process.env.PATH, PEROUN_FAKE_OWNER: "1" };
  for (const name of ["SystemRoot", "SYSTEMROOT", "windir", "TEMP", "TMP"]) {
    if (process.env[name] !== undefined) env[name] = process.env[name];
  }
  return env;
};

type Event = { kind: string; account?: string; methods?: unknown[] };

test("an_auth_required_carries_the_connection", async () => {
  const lines: string[] = [];
  const acp = createAcpBackend({ env: quietEnv() as NodeJS.ProcessEnv });
  const server = createServer(createMockBackend(), (l) => lines.push(l), { acp });
  closers.push(() => server.closeAll());
  const scenario = join(dir, "auth-required.json");
  writeFileSync(
    scenario,
    JSON.stringify({
      authRequired: true,
      initialize: {
        protocolVersion: 1,
        agentCapabilities: { loadSession: true },
        authMethods: [{ id: "fake-login", name: "Fake login", description: "Opens a fake page" }],
        agentInfo: { name: "fake-agent", version: "0.0.1" },
      },
    }),
  );
  let next = 100;
  const start = (sessionKey: string, extra: Record<string, unknown>) =>
    server.handle(
      JSON.stringify({
        jsonrpc: "2.0",
        id: next++,
        method: "session/start",
        params: {
          sessionKey,
          cwd: dir,
          agent: {
            program: process.execPath,
            args: [FAKE, scenario],
            name: "fake-agent",
            ...extra,
          },
        },
      }),
    );
  const cards = (key: string): Event[] =>
    lines
      .map(
        (l) => JSON.parse(l) as { method?: string; params?: { sessionKey: string; event: Event } },
      )
      .filter((m) => m.method === "session/event" && m.params?.sessionKey === key)
      .map((m) => m.params?.event as Event)
      .filter((e) => e.kind === "authRequired");
  const until = (check: () => void) => vi.waitFor(check, { timeout: 20_000, interval: 20 });

  await start("k-on-connection", {
    connection: "agent-fake-1",
    env: { FAKE_AGENT_HOME: join(dir, "agent-fake-1") },
  });
  await start("k-own-setup", {});
  await until(() => expect(cards("k-on-connection")).toHaveLength(1));
  await until(() => expect(cards("k-own-setup")).toHaveLength(1));

  const [onConnection] = cards("k-on-connection");
  expect(onConnection?.account).toBe("agent-fake-1");
  expect(onConnection?.methods ?? [], "no methods: the connection signs in in Settings").toEqual(
    [],
  );
  const [own] = cards("k-own-setup");
  expect(own?.account).toBeUndefined();
  expect(own?.methods).toHaveLength(1);
  expect((own?.methods?.[0] as { id?: string } | undefined)?.id).toBe("fake-login");
});
