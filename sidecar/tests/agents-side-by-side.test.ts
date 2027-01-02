import { existsSync, mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { fileURLToPath } from "node:url";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { createAcpBackend } from "../src/acp/backend.js";
import { runningProcesses } from "../src/acp/processes.js";
import { createClaudeBackend } from "../src/claude/backend.js";
import { createServer } from "../src/server.js";

const FAKE = fileURLToPath(new URL("../../fixtures/acp/fake-agent.mjs", import.meta.url));
const OWNER_KEY = "sk-FAKE-owner-0000";
const OWNER_GH = "FAKE-owner-gh";
const OWNER_MODEL = "fake-owner-model";

type Env = Record<string, string | undefined>;
type Msg = {
  id?: number;
  result?: unknown;
  error?: { code: number; message: string };
  method?: string;
  params?: { sessionKey: string; event: { kind: string } };
};

let dir = "";
let lines: string[] = [];
let server: ReturnType<typeof createServer>;
let startEnv: Env = {};
let startCopy: Env = {};
let processCopy: Env = {};
let claudeOptions: Record<string, unknown>[] = [];
let next = 1;

// The owner's setup as the sidecar saw it at start: fake values only.
const ownerEnv = (): Env => {
  const env: Env = {
    PATH: process.env.PATH,
    OPENAI_API_KEY: OWNER_KEY,
    GH_TOKEN: OWNER_GH,
    PEROUN_FAKE_OWNER: "1",
    KIMI_MODEL_NAME: OWNER_MODEL,
    KIMI_API_KEY: "FAKE-owner-kimi",
  };
  for (const name of ["SystemRoot", "SYSTEMROOT", "windir", "TEMP", "TMP"]) {
    if (process.env[name] !== undefined) env[name] = process.env[name];
  }
  return env;
};

// A query that records its options and stays open.
const fakeQuery = ({ options }: { prompt: AsyncIterable<unknown>; options: object }) => {
  claudeOptions.push(options as Record<string, unknown>);
  return {
    [Symbol.asyncIterator]: () => ({ next: () => new Promise<never>(() => {}) }),
    interrupt: async () => {},
    setPermissionMode: async () => {},
    close: () => {},
  };
};

beforeEach(() => {
  dir = mkdtempSync(join(tmpdir(), "peroun-side-by-side-"));
  lines = [];
  claudeOptions = [];
  startEnv = ownerEnv();
  startCopy = { ...startEnv };
  processCopy = { ...process.env };
  const claude = createClaudeBackend(fakeQuery as never, async () => "2.1.355");
  const acp = createAcpBackend({ env: startEnv as NodeJS.ProcessEnv });
  server = createServer(claude, (l) => lines.push(l), { acp });
});

afterEach(async () => {
  await server.closeAll();
  await vi.waitFor(() => expect(runningProcesses()).toBe(0), { timeout: 10_000, interval: 50 });
  rmSync(dir, { recursive: true, force: true });
});

const folder = (name: string) => {
  const path = join(dir, name);
  mkdirSync(path, { recursive: true });
  return path;
};

const call = async (method: string, params: unknown): Promise<Msg> => {
  const id = next++;
  await server.handle(JSON.stringify({ jsonrpc: "2.0", id, method, params }));
  const found = lines.map((l) => JSON.parse(l) as Msg).find((m) => m.id === id);
  if (!found) throw new Error(`no reply for ${method}`);
  return found;
};

const logOf = (key: string) => join(dir, `${key}.log`);

// An agent session of the fake agent; its first log line is the environment it got.
const agentStart = (key: string, name: string, extra: Record<string, unknown> = {}) => {
  const scenario = join(dir, `${key}.json`);
  writeFileSync(
    scenario,
    JSON.stringify({ log: logOf(key), logEnv: true, delayMs: { "session/new": 300 } }),
  );
  return call("session/start", {
    sessionKey: key,
    cwd: dir,
    agent: { program: process.execPath, args: [FAKE, scenario], name, ...extra },
  });
};

const envOf = (key: string): Env => {
  const first = readFileSync(logOf(key), "utf8").split("\n")[0] as string;
  return JSON.parse(first).env as Env;
};

const kindsOf = (key: string) =>
  lines
    .map((l) => JSON.parse(l) as Msg)
    .filter((m) => m.method === "session/event" && m.params?.sessionKey === key)
    .map((m) => m.params?.event.kind);

const until = (check: () => void) => vi.waitFor(check, { timeout: 20_000, interval: 20 });

const ready = (keys: string[]) =>
  until(() => {
    for (const key of keys) {
      expect(existsSync(logOf(key)), key).toBe(true);
      expect(kindsOf(key), key).toContain("ready");
    }
  });

const holds = (env: Env, folders: string[]) =>
  Object.values(env).some((v) => folders.some((f) => v?.includes(f)));

const unchanged = () => {
  expect(startEnv, "the sidecar's start environment").toEqual(startCopy);
  expect({ ...process.env }, "the sidecar's own environment").toEqual(processCopy);
};

test("four_sessions_run_at_once_each_with_its_own_env", async () => {
  const claudeFolder = folder("accounts-fake-sub");
  const codexFolder = folder("agent-fake-codex");
  const kimiFolder = folder("agent-fake-kimi");
  const all = [claudeFolder, codexFolder, kimiFolder];
  const replies = await Promise.all([
    call("session/start", {
      sessionKey: "k-default",
      cwd: dir,
      claudePath: "/opt/fake/bin/claude",
      configDir: claudeFolder,
    }),
    agentStart("k-codex", "codex-acp", {
      env: { CODEX_HOME: codexFolder },
      unset: ["OPENAI_API_KEY", "CODEX_API_KEY"],
      unsetPrefixes: [],
      connection: "agent-fake-codex",
    }),
    agentStart("k-copilot", "copilot"),
    agentStart("k-gemini", "gemini"),
    agentStart("k-kimi", "kimi", {
      env: { KIMI_CODE_HOME: kimiFolder },
      unset: ["KIMI_API_KEY", "OPENAI_API_KEY"],
      unsetPrefixes: ["KIMI_MODEL_"],
      connection: "agent-fake-kimi",
    }),
  ]);
  for (const reply of replies) expect(reply.error, JSON.stringify(reply)).toBeUndefined();
  const agents = ["k-codex", "k-copilot", "k-gemini", "k-kimi"];
  await ready(agents);
  expect(runningProcesses(), "every agent runs at once").toBe(agents.length);
  for (const key of ["k-default", ...agents]) expect(kindsOf(key), key).not.toContain("closed");

  const codex = envOf("k-codex");
  expect(codex.CODEX_HOME).toBe(codexFolder);
  expect(codex).not.toHaveProperty("OPENAI_API_KEY");
  expect(codex).not.toHaveProperty("CODEX_API_KEY");
  expect(codex.KIMI_MODEL_NAME, "no prefix asked").toBe(OWNER_MODEL);
  expect(codex.PEROUN_FAKE_OWNER).toBe("1");
  expect(holds(codex, [claudeFolder, kimiFolder])).toBe(false);

  const kimi = envOf("k-kimi");
  expect(kimi.KIMI_CODE_HOME).toBe(kimiFolder);
  for (const gone of ["KIMI_MODEL_NAME", "KIMI_API_KEY", "OPENAI_API_KEY", "CODEX_HOME"]) {
    expect(kimi, gone).not.toHaveProperty(gone);
  }
  expect(holds(kimi, [claudeFolder, codexFolder])).toBe(false);

  for (const key of ["k-copilot", "k-gemini"]) {
    const own = envOf(key);
    expect(own.OPENAI_API_KEY, key).toBe(OWNER_KEY);
    expect(own.GH_TOKEN, key).toBe(OWNER_GH);
    expect(own.PEROUN_FAKE_OWNER, key).toBe("1");
    expect(own.KIMI_MODEL_NAME, key).toBe(OWNER_MODEL);
    for (const name of ["CODEX_HOME", "KIMI_CODE_HOME", "CLAUDE_CONFIG_DIR"]) {
      expect(own, `${key} ${name}`).not.toHaveProperty(name);
    }
    expect(holds(own, all), key).toBe(false);
  }

  expect(claudeOptions).toHaveLength(1);
  const claude = (claudeOptions[0]?.env ?? {}) as Env;
  expect(claude.CLAUDE_CONFIG_DIR).toBe(claudeFolder);
  // The default agent keeps the sidecar's own values (a test gate sets them); no connection's.
  expect(claude.CODEX_HOME).toBe(process.env.CODEX_HOME);
  expect(claude.KIMI_CODE_HOME).toBe(process.env.KIMI_CODE_HOME);
  expect(holds(claude, [codexFolder, kimiFolder])).toBe(false);
  unchanged();
});

test("two_connections_of_one_agent_stay_apart", async () => {
  const a = folder("agent-fake-a");
  const b = folder("agent-fake-b");
  const on = (home: string, id: string) => ({
    env: { CODEX_HOME: home },
    unset: ["OPENAI_API_KEY", "CODEX_API_KEY"],
    unsetPrefixes: [],
    connection: id,
  });
  const replies = await Promise.all([
    agentStart("k-codex-a", "codex-acp", on(a, "agent-fake-a")),
    agentStart("k-codex-b", "codex-acp", on(b, "agent-fake-b")),
  ]);
  for (const reply of replies) expect(reply.error, JSON.stringify(reply)).toBeUndefined();
  await ready(["k-codex-a", "k-codex-b"]);
  expect(runningProcesses()).toBe(2);
  const first = envOf("k-codex-a");
  const second = envOf("k-codex-b");
  expect(first.CODEX_HOME).toBe(a);
  expect(second.CODEX_HOME).toBe(b);
  expect(holds(first, [b])).toBe(false);
  expect(holds(second, [a])).toBe(false);
  for (const env of [first, second]) expect(env).not.toHaveProperty("OPENAI_API_KEY");
  unchanged();
});

test("a_later_session_gets_no_connection_variable", async () => {
  const home = folder("agent-fake-codex");
  const opened = await agentStart("k-codex", "codex-acp", {
    env: { CODEX_HOME: home },
    unset: ["OPENAI_API_KEY", "CODEX_API_KEY"],
    unsetPrefixes: [],
    connection: "agent-fake-codex",
  });
  expect(opened.error).toBeUndefined();
  await ready(["k-codex"]);
  expect(envOf("k-codex").CODEX_HOME).toBe(home);
  const closed = await call("session/close", { sessionKey: "k-codex" });
  expect(closed.error).toBeUndefined();
  await vi.waitFor(() => expect(runningProcesses()).toBe(0), { timeout: 10_000, interval: 50 });

  const later = await agentStart("k-gemini", "gemini");
  expect(later.error).toBeUndefined();
  await ready(["k-gemini"]);
  const gemini = envOf("k-gemini");
  expect(gemini).not.toHaveProperty("CODEX_HOME");
  expect(gemini.OPENAI_API_KEY, "the owner's own setup").toBe(OWNER_KEY);
  expect(gemini.GH_TOKEN).toBe(OWNER_GH);
  expect(holds(gemini, [home])).toBe(false);
  unchanged();
});
