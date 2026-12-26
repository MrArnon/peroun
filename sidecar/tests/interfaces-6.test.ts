import { afterEach, expect, test } from "vitest";
import { createAcpBackend } from "../src/acp/backend.js";
import { openAgent } from "../src/acp/connection.js";
import { describe as describeAgent, listSessions } from "../src/acp/list.js";
import { reportProcess, setProcessReporter } from "../src/acp/processes.js";
import * as types from "../src/acp/types.js";
import type { AgentBackend, AgentSession } from "../src/backend.js";
import { createClaudeBackend } from "../src/claude/backend.js";
import { createMockBackend, type MockBackend } from "../src/mock-backend.js";
import type { AgentDescription, Listing, StartParams } from "../src/protocol.js";
import { createServer } from "../src/server.js";

type Msg = {
  jsonrpc?: string;
  id?: number;
  result?: unknown;
  error?: { code: number; message: string };
  method?: string;
  params?: unknown;
};

type Recorded = { method: string; args: unknown[] };

const INVALID_PARAMS = -32602;
const METHOD_NOT_FOUND = -32601;

const WIN = process.platform === "win32";
const ROOT = WIN ? "C:\\fake" : "/tmp/fake";
const DATA = `${ROOT}-data`;
const WORK = `${ROOT}-work`;

const LAUNCH = {
  program: WIN ? "C:\\fake-agent\\fake-agent.exe" : "/opt/fake-agent/bin/fake-agent",
  args: ["--fake-acp"],
  name: "fake-agent --fake-acp",
};

const LISTING: Listing = {
  supported: true,
  sessions: [{ sessionId: "fake-s-1", cwd: "/tmp/fake-work", title: null, updatedMs: null }],
  truncated: false,
  dropped: 0,
};

const DESCRIPTION: AgentDescription = {
  protocolVersion: 1,
  name: "fake-agent",
  version: "0.0.0-fake",
  loadSession: false,
  listSessions: true,
  resumeSession: false,
  closeSession: false,
  images: false,
  authMethods: [],
};

const recordingSession = (calls: Recorded[], optional: boolean): AgentSession => {
  const record =
    (method: string) =>
    async (...args: unknown[]) => {
      calls.push({ method, args });
    };
  const base: AgentSession = {
    prompt: async () => {},
    interrupt: async () => {},
    setMode: async () => {},
    respond: () => {},
    close: record("close") as AgentSession["close"],
  };
  if (!optional) return base;
  return {
    ...base,
    setAgentMode: record("setAgentMode"),
    setConfig: record("setConfig"),
    authenticate: record("authenticate"),
  } as AgentSession;
};

type Harness = {
  lines: string[];
  mock: MockBackend;
  acpStarts: StartParams[];
  calls: Recorded[];
  toolCalls: Recorded[];
  server: ReturnType<typeof createServer>;
  call: (method: string, params: unknown) => Promise<Msg>;
};

const open = (optional = true): Harness => {
  const lines: string[] = [];
  const mock = createMockBackend();
  const acpStarts: StartParams[] = [];
  const calls: Recorded[] = [];
  const toolCalls: Recorded[] = [];
  const acp: AgentBackend = {
    start: async (p) => {
      acpStarts.push(p);
      return recordingSession(calls, optional);
    },
  };
  const tools = {
    listSessions: async (agent: unknown, cwd: unknown) => {
      toolCalls.push({ method: "listSessions", args: [agent, cwd] });
      return LISTING;
    },
    describe: async (agent: unknown, cwd: unknown) => {
      toolCalls.push({ method: "describe", args: [agent, cwd] });
      return DESCRIPTION;
    },
  };
  const server = createServer(mock, (l) => lines.push(l), { acp, tools });
  let next = 1;
  const call = async (method: string, params: unknown) => {
    const id = next++;
    await server.handle(JSON.stringify({ jsonrpc: "2.0", id, method, params }));
    const found = lines.map((l) => JSON.parse(l) as Msg).find((m) => m.id === id);
    if (!found) throw new Error(`no reply for ${method}`);
    return found;
  };
  return { lines, mock, acpStarts, calls, toolCalls, server, call };
};

const acpStart = (h: Harness, sessionKey: string, agent: unknown = LAUNCH) =>
  h.call("session/start", { sessionKey, cwd: WORK, agent });

afterEach(() => setProcessReporter(null));

test("initialize_names_both_backends", async () => {
  const h = open();
  const r = await h.call("initialize", {});
  expect(r.result).toEqual({ protocolVersion: 1, backends: ["claude", "acp"] });
});

test("new_methods_are_routed", async () => {
  const h = open();
  expect((await acpStart(h, "a1")).result).toEqual({ sessionKey: "a1" });
  const ok = async (method: string, params: object) => {
    const r = await h.call(method, { sessionKey: "a1", ...params });
    expect(r.error, `${method} ${JSON.stringify(params)}`).toBeUndefined();
    expect(r.result).toEqual({});
  };
  const refused = async (method: string, params: object) => {
    const before = h.calls.length;
    const r = await h.call(method, { sessionKey: "a1", ...params });
    expect(r.error?.code, `${method} ${JSON.stringify(params)}`).toBe(INVALID_PARAMS);
    expect(h.calls).toHaveLength(before);
  };

  await ok("session/setAgentMode", { modeId: "fake-plan" });
  await ok("session/setAgentMode", { modeId: "m".repeat(types.MAX_OPTION_VALUE_CHARS) });
  await ok("session/setConfig", { configId: "fake-model", value: "fake-small" });
  await ok("session/setConfig", { configId: "c".repeat(types.MAX_OPTION_ID_CHARS), value: true });
  await ok("session/setConfig", { configId: "fake-brief", value: "" });
  await ok("session/authenticate", { methodId: "fake-login" });
  await ok("session/authenticate", { methodId: "" });
  await ok("session/authenticate", { methodId: "a".repeat(types.MAX_AUTH_METHOD_ID_CHARS) });
  expect(h.calls).toEqual([
    { method: "setAgentMode", args: ["fake-plan"] },
    { method: "setAgentMode", args: ["m".repeat(200)] },
    { method: "setConfig", args: ["fake-model", "fake-small"] },
    { method: "setConfig", args: ["c".repeat(200), true] },
    { method: "setConfig", args: ["fake-brief", ""] },
    { method: "authenticate", args: ["fake-login"] },
    { method: "authenticate", args: [""] },
    { method: "authenticate", args: ["a".repeat(64)] },
  ]);

  await refused("session/setAgentMode", { modeId: "" });
  await refused("session/setAgentMode", { modeId: "m".repeat(201) });
  await refused("session/setAgentMode", { modeId: 7 });
  await refused("session/setConfig", { configId: "", value: "x" });
  await refused("session/setConfig", { configId: "c".repeat(201), value: "x" });
  await refused("session/setConfig", { configId: "fake-model", value: "v".repeat(201) });
  await refused("session/setConfig", { configId: "fake-model", value: 3 });
  await refused("session/setConfig", { configId: "fake-model", value: null });
  await refused("session/authenticate", { methodId: "a".repeat(65) });
  await refused("session/authenticate", { methodId: null });

  const bare = open(false);
  await acpStart(bare, "b1");
  for (const [method, params] of [
    ["session/setAgentMode", { modeId: "fake-plan" }],
    ["session/setConfig", { configId: "fake-model", value: "fake-small" }],
    ["session/authenticate", { methodId: "fake-login" }],
  ] as const) {
    const r = await bare.call(method, { sessionKey: "b1", ...params });
    expect(r.error?.code, method).toBe(METHOD_NOT_FOUND);
  }

  const listed = await h.call("agent/listSessions", { agent: LAUNCH, cwd: DATA });
  expect(listed.result).toEqual(LISTING);
  const described = await h.call("agent/describe", { agent: LAUNCH, cwd: DATA });
  expect(described.result).toEqual(DESCRIPTION);
  expect(h.toolCalls).toEqual([
    { method: "listSessions", args: [LAUNCH, DATA] },
    { method: "describe", args: [LAUNCH, DATA] },
  ]);
  for (const method of ["agent/listSessions", "agent/describe"]) {
    for (const params of [
      { agent: LAUNCH, cwd: "fake-data" },
      { agent: { ...LAUNCH, program: "fake-agent" }, cwd: DATA },
      { agent: { ...LAUNCH, name: "" }, cwd: DATA },
      { cwd: DATA },
    ]) {
      const r = await h.call(method, params);
      expect(r.error?.code, `${method} ${JSON.stringify(params)}`).toBe(INVALID_PARAMS);
    }
  }
  expect(h.toolCalls).toHaveLength(2);
});

test("acp_start_needs_an_absolute_program", async () => {
  const h = open();
  const refusedLaunches = [
    { ...LAUNCH, program: "fake-agent" },
    { ...LAUNCH, program: "./bin/fake-agent" },
    { ...LAUNCH, args: Array.from({ length: 33 }, (_, i) => `--fake-${i}`) },
    { ...LAUNCH, args: ["a".repeat(1_025)] },
    { ...LAUNCH, args: ["--fake\nsecond-line"] },
    { ...LAUNCH, args: ["--fake\rreturn"] },
    { ...LAUNCH, args: ["--fake\u0000nul"] },
    { ...LAUNCH, args: [7] },
    { ...LAUNCH, name: "" },
    { ...LAUNCH, name: "n".repeat(101) },
    { program: LAUNCH.program, args: [] },
  ];
  for (const [i, agent] of refusedLaunches.entries()) {
    const r = await acpStart(h, `bad-${i}`, agent);
    expect(r.error?.code, JSON.stringify(agent).slice(0, 80)).toBe(INVALID_PARAMS);
  }
  expect(h.acpStarts).toEqual([]);
  expect(h.mock.started).toEqual([]);

  const widest = {
    program: LAUNCH.program,
    args: Array.from({ length: 32 }, () => "a".repeat(1_024)),
    name: "n".repeat(100),
  };
  const r = await acpStart(h, "wide", widest);
  expect(r.result).toEqual({ sessionKey: "wide" });
  expect(h.acpStarts).toHaveLength(1);
  expect(h.acpStarts[0]?.agent).toEqual(widest);
  expect(h.acpStarts[0]?.sessionKey).toBe("wide");
  expect(h.mock.started).toEqual([]);
});

test("default_start_still_needs_its_path", async () => {
  const h = open();
  const missing = await h.call("session/start", { sessionKey: "d0", cwd: "/tmp/work" });
  expect(missing.error?.code).toBe(INVALID_PARAMS);
  expect(h.mock.started).toEqual([]);

  const params = { sessionKey: "d1", cwd: "/tmp/work", claudePath: "/usr/bin/fake-claude" };
  const r = await h.call("session/start", params);
  expect(r.result).toEqual({ sessionKey: "d1" });
  expect(h.mock.started).toEqual([params]);
  expect(h.acpStarts).toEqual([]);
});

test("new_methods_answer_not_available_yet", async () => {
  const lines: string[] = [];
  const server = createServer(createMockBackend(), (l) => lines.push(l), {
    acp: createAcpBackend(),
    tools: { listSessions, describe: describeAgent },
  });
  const call = async (id: number, method: string, params: unknown) => {
    await server.handle(JSON.stringify({ jsonrpc: "2.0", id, method, params }));
    return lines.map((l) => JSON.parse(l) as Msg).find((m) => m.id === id);
  };
  const answers = [
    await call(1, "session/start", { sessionKey: "n1", cwd: WORK, agent: LAUNCH }),
    await call(2, "agent/listSessions", { agent: LAUNCH, cwd: DATA }),
    await call(3, "agent/describe", { agent: LAUNCH, cwd: DATA }),
  ];
  for (const answer of answers) {
    expect(answer?.result).toBeUndefined();
    expect(answer?.error?.code).toBe(-32000);
    expect(answer?.error?.message).toBe("Not available yet");
  }
  expect(types.NOT_AVAILABLE).toBe("Not available yet");
  await expect(listSessions(LAUNCH, DATA)).rejects.toThrow("Not available yet");
  await expect(describeAgent(LAUNCH, DATA)).rejects.toThrow("Not available yet");
  expect(() => openAgent(LAUNCH, WORK, {})).toThrow("Not available yet");
});

test("close_all_says_quitting", async () => {
  const closes: { key: string; args: unknown[] }[] = [];
  const closing = (key: string): AgentSession => ({
    prompt: async () => {},
    interrupt: async () => {},
    setMode: async () => {},
    respond: () => {},
    close: (async (...args: unknown[]) => {
      closes.push({ key, args });
    }) as AgentSession["close"],
  });
  const backend: AgentBackend = { start: async (p) => closing(p.sessionKey) };
  const acp: AgentBackend = { start: async (p) => closing(p.sessionKey) };
  const lines: string[] = [];
  const server = createServer(backend, (l) => lines.push(l), { acp });
  const send = (id: number, method: string, params: unknown) =>
    server.handle(JSON.stringify({ jsonrpc: "2.0", id, method, params }));
  await send(1, "session/start", { sessionKey: "c1", cwd: "/tmp/work", claudePath: "/c" });
  await send(2, "session/start", { sessionKey: "c2", cwd: WORK, agent: LAUNCH });
  await send(3, "session/start", { sessionKey: "c3", cwd: WORK, agent: LAUNCH });

  await send(4, "session/close", { sessionKey: "c3" });
  expect(closes).toHaveLength(1);
  expect(closes[0]?.key).toBe("c3");
  expect(closes[0]?.args[0]).toBeUndefined();

  await server.closeAll();
  const quitting = closes.slice(1).sort((a, b) => a.key.localeCompare(b.key));
  expect(quitting).toEqual([
    { key: "c1", args: [{ quitting: true }] },
    { key: "c2", args: [{ quitting: true }] },
  ]);
});

test("process_reports_become_notifications", async () => {
  const lines: string[] = [];
  const server = createServer(createMockBackend(), (l) => lines.push(l));
  expect(typeof server.processReport).toBe("function");
  reportProcess({ pid: 4_194_400, startMs: 1_000_000, running: true });
  expect(lines).toEqual([]);
  setProcessReporter(server.processReport);
  reportProcess({ pid: 4_194_401, startMs: 1_000_000, running: true });
  const out = lines.map((l) => JSON.parse(l) as Msg);
  expect(out).toEqual([
    {
      jsonrpc: "2.0",
      method: "agent/process",
      params: { pid: 4_194_401, startMs: 1_000_000, running: true },
    },
  ]);
  expect(out[0]?.params).not.toHaveProperty("sessionKey");
  expect(out[0]).not.toHaveProperty("id");
});

const LIMITS_TABLE: Record<string, number> = {
  MAX_MESSAGE_BYTES: 8_388_608,
  MAX_PENDING_WRITE_BYTES: 16_777_216,
  STDERR_RING_BYTES: 262_144,
  STDERR_TAIL_CHARS: 2_000,
  MAX_MALFORMED_LINES: 100,
  MAX_EVENT_BYTES: 8_388_608,
  MAX_PERIOD_EVENT_BYTES: 67_108_864,
  MAX_PERIOD_EVENTS: 10_000,
  MAX_CHUNK_CHARS: 1_048_576,
  MAX_PERIOD_TEXT_BYTES: 4_194_304,
  MAX_PERIOD_TOOL_CALLS: 2_000,
  MAX_PERIOD_TOOL_STATE_BYTES: 33_554_432,
  MAX_TOOL_UPDATES_PER_CALL: 100,
  MAX_TOOL_ID_CHARS: 128,
  MAX_TITLE_CHARS: 500,
  MAX_TOOL_CONTENT_ITEMS: 64,
  MAX_DIFF_BYTES: 2_097_152,
  MAX_CALL_DIFF_BYTES: 3_145_728,
  MAX_LOCATIONS: 50,
  MAX_PATH_CHARS: 4_096,
  MAX_RAW_INPUT_CHARS: 65_536,
  MAX_RESULT_CHARS: 65_536,
  MAX_PLAN_ENTRIES: 200,
  MAX_PLAN_ENTRY_CHARS: 1_000,
  MAX_COMMANDS: 500,
  MAX_COMMAND_NAME_CHARS: 100,
  MAX_COMMAND_DESCRIPTION_CHARS: 500,
  MAX_COMMAND_HINT_CHARS: 200,
  MAX_MODES: 50,
  MAX_MODE_ID_CHARS: 64,
  MAX_MODE_NAME_CHARS: 100,
  MAX_MODE_DESCRIPTION_CHARS: 500,
  MAX_OPTIONS: 50,
  MAX_OPTION_VALUES: 200,
  MAX_OPTION_ID_CHARS: 200,
  MAX_OPTION_VALUE_CHARS: 200,
  MAX_OPTION_NAME_CHARS: 200,
  MAX_OPTION_DESCRIPTION_CHARS: 500,
  MAX_AUTH_METHODS: 10,
  MAX_AUTH_METHOD_ID_CHARS: 64,
  MAX_AUTH_METHOD_NAME_CHARS: 100,
  MAX_AUTH_METHOD_DESCRIPTION_CHARS: 500,
  MAX_PERMISSION_OPTIONS: 10,
  MAX_PERMISSION_OPTION_NAME_CHARS: 100,
  MAX_OPEN_PERMISSIONS: 32,
  MAX_HELD_PROMPTS: 16,
  MAX_HELD_PROMPT_BYTES: 33_554_432,
  MAX_SESSION_KEPT_BYTES: 155_451_392,
  MAX_NOTICE_CHARS: 2_000,
  MAX_INFO_CHARS: 100,
  MAX_RPC_ERROR_CHARS: 500,
  MIN_MASKED_VALUE_CHARS: 8,
  MAX_LISTED_SESSIONS: 5_000,
  MAX_LIST_PAGES: 20,
  MAX_LISTED_TITLE_CHARS: 500,
  MAX_AGENT_PROCESSES: 16,
  MAX_LAUNCH_ARGS: 32,
  MAX_LAUNCH_ARG_CHARS: 1_024,
  MAX_LAUNCH_NAME_CHARS: 100,
};

test("limits_match_the_spec", () => {
  const exported = types as unknown as Record<string, unknown>;
  for (const [name, value] of Object.entries(LIMITS_TABLE)) {
    expect(exported[name], name).toBe(value);
  }
  const numbers = Object.entries(exported).filter(([, v]) => typeof v === "number");
  for (const [name, value] of numbers) {
    expect(LIMITS_TABLE[name], `${name} is not in the Limits table`).toBe(value);
  }
  expect(types.MAX_SESSION_KEPT_BYTES).toBe(155_451_392);
  expect(types.SESSION_ID.source).toBe("^[A-Za-z0-9][A-Za-z0-9._:-]{0,127}$");
  expect(types.EVENT_CLASS).toEqual({
    control: [
      "ready",
      "turnEnd",
      "error",
      "closed",
      "authRequired",
      "permissionRequest",
      "requestCancelled",
      "promptBlocked",
    ],
    state: [
      "plan",
      "configOptions",
      "agentModes",
      "models",
      "modeChanged",
      "commands",
      "contextUsage",
    ],
  });
  expect(types.SIDECAR_LOADER_VARS).toEqual([
    "NODE_OPTIONS",
    "NODE_PATH",
    "NODE_REPL_EXTERNAL_MODULE",
    "NODE_PRESERVE_SYMLINKS",
    "NODE_PRESERVE_SYMLINKS_MAIN",
    "NODE_ICU_DATA",
    "NODE_V8_COVERAGE",
    "NODE_COMPILE_CACHE",
    "LD_PRELOAD",
    "LD_LIBRARY_PATH",
    "LD_AUDIT",
    "DYLD_INSERT_LIBRARIES",
    "DYLD_LIBRARY_PATH",
    "DYLD_FRAMEWORK_PATH",
    "DYLD_FALLBACK_LIBRARY_PATH",
  ]);
  expect(types.AGENT_ENV_PREFIX).toBe("PEROUN_AGENT_ENV_");
  expect(types.MASK).toBe("…");
});

test("default_agent_gets_loader_variables_back", async () => {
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
  const saved = { ...process.env };
  delete process.env.NODE_OPTIONS;
  process.env.PEROUN_AGENT_ENV_NODE_OPTIONS = "--no-warnings";
  try {
    const backend = createClaudeBackend(queryFn as never, async () => "2.1.355");
    const session = await backend.start(
      { sessionKey: "k", cwd: "/tmp", claudePath: "/bin/fake-claude" },
      () => {},
    );
    void session.close();
  } finally {
    for (const k of Object.keys(process.env)) if (!(k in saved)) delete process.env[k];
    for (const [k, v] of Object.entries(saved)) process.env[k] = v;
  }
  const env = options.env as Record<string, string | undefined>;
  expect(env.NODE_OPTIONS).toBe("--no-warnings");
  expect(Object.keys(env).filter((k) => k.toUpperCase().startsWith("PEROUN_AGENT_ENV_"))).toEqual(
    [],
  );
});
