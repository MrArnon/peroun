import { spawn as realSpawn } from "node:child_process";
import { existsSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { fileURLToPath } from "node:url";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { authStatus, logout, signIn } from "../src/acp/account.js";
import { createAcpBackend } from "../src/acp/backend.js";
import { type ConnectionDeps, INITIALIZE_PARAMS, type SpawnFn } from "../src/acp/connection.js";
import { describe as describeAgent } from "../src/acp/list.js";
import { acquireSlot, runningProcesses, setProcessReporter } from "../src/acp/processes.js";
import { MAX_AGENT_PROCESSES, TEXT } from "../src/acp/types.js";
import type { AgentLaunch } from "../src/protocol.js";

type Dict = Record<string, unknown>;

const SLOW = { timeout: 60_000 };
const ACCOUNT_AGENT = fileURLToPath(new URL("./fake-account-agent.mjs", import.meta.url));
const FAKE_AGENT = fileURLToPath(new URL("../../fixtures/acp/fake-agent.mjs", import.meta.url));
const FIXTURE = JSON.parse(
  readFileSync(
    fileURLToPath(new URL("../../fixtures/release-1-1/account.json", import.meta.url)),
    "utf8",
  ),
) as {
  initializeResponseAgentCapabilities: Dict;
  authMethods: Dict[];
  requests: {
    authStatus: { method: string; params: Dict };
    logout: { method: string; params: Dict };
  };
  answers: Record<string, Dict>;
};

const AGENT_INFO = { name: "fake-agent", version: "0.0.1" };
const DECLARED = {
  protocolVersion: 1,
  agentCapabilities: { loadSession: false, ...FIXTURE.initializeResponseAgentCapabilities },
  authMethods: FIXTURE.authMethods,
  agentInfo: AGENT_INFO,
};
const PLAIN = {
  protocolVersion: 1,
  agentCapabilities: { loadSession: false },
  authMethods: FIXTURE.authMethods,
  agentInfo: AGENT_INFO,
};
const AGENT_METHOD = "sample-agent-login";
const TERMINAL_METHOD = "sample-terminal-login";

let dir = "";
let written = 0;

beforeEach(() => {
  dir = mkdtempSync(join(tmpdir(), "peroun-acp-account-"));
});

afterEach(() => {
  setProcessReporter(null);
  rmSync(dir, { recursive: true, force: true });
});

const logPath = () => join(dir, `agent-${written}.log`);

const launchOf = (script: string, scenario: object): { agent: AgentLaunch; log: string } => {
  written += 1;
  const log = logPath();
  const path = join(dir, `scenario-${written}.json`);
  writeFileSync(path, JSON.stringify({ log, ...scenario }));
  return { agent: { program: process.execPath, args: [script, path], name: "fake-agent" }, log };
};
const accountAgent = (scenario: object) => launchOf(ACCOUNT_AGENT, scenario);

const received = (log: string): Dict[] =>
  existsSync(log)
    ? readFileSync(log, "utf8")
        .split("\n")
        .filter((line) => line.trim() !== "")
        .map((line) => JSON.parse(line) as { received?: Dict })
        .flatMap((entry) => (entry.received ? [entry.received] : []))
    : [];
const sent = (log: string, method: string) => received(log).filter((m) => m.method === method);

const isAlive = (pid: number) => {
  try {
    process.kill(pid, 0);
    return true;
  } catch (e) {
    return (e as NodeJS.ErrnoException).code === "EPERM";
  }
};

const watchPids = () => {
  const pids: number[] = [];
  setProcessReporter((r) => {
    if (r.running) pids.push(r.pid);
  });
  return pids;
};

const expectStopped = (pids: number[]) => {
  expect(pids).toHaveLength(1);
  expect(isAlive(pids[0] as number)).toBe(false);
  expect(runningProcesses()).toBe(0);
};

const statusFor = async (answer: unknown, initialize: object = DECLARED) => {
  const { agent, log } = accountAgent({ initialize, answers: { "auth/status": answer } });
  const pids = watchPids();
  const status = await authStatus(agent, dir);
  expectStopped(pids);
  return { status, log };
};

test("initialize_declares_terminal_auth", SLOW, async () => {
  expect(INITIALIZE_PARAMS("0.9.0").clientCapabilities).toEqual({
    fs: { readTextFile: false, writeTextFile: false },
    terminal: false,
    auth: { terminal: true },
  });

  const logs: string[] = [];
  const described = launchOf(FAKE_AGENT, {});
  await describeAgent(described.agent, dir);
  logs.push(described.log);

  const account = {
    initialize: DECLARED,
    answers: { "auth/status": {}, logout: {}, authenticate: {} },
  };
  for (const run of [
    (a: AgentLaunch) => authStatus(a, dir),
    (a: AgentLaunch) => logout(a, dir),
    (a: AgentLaunch) => signIn(a, dir, AGENT_METHOD),
  ]) {
    const { agent, log } = accountAgent(account);
    await run(agent);
    logs.push(log);
  }

  const started = launchOf(FAKE_AGENT, {});
  const session = await createAcpBackend().start(
    { sessionKey: "fake-k1", cwd: dir, agent: started.agent } as never,
    (() => {}) as never,
  );
  await vi.waitFor(() => expect(sent(started.log, "session/new")).toHaveLength(1), {
    timeout: 15_000,
  });
  await session.close();
  logs.push(started.log);

  for (const log of logs) {
    const inits = sent(log, "initialize");
    expect(inits, log).toHaveLength(1);
    const caps = ((inits[0]?.params ?? {}) as Dict).clientCapabilities as Dict;
    expect(caps.auth, log).toEqual({ terminal: true });
    expect(caps).toHaveProperty("fs");
    expect(caps).toHaveProperty("terminal");
  }
});

test("auth_status_answers_where_declared", SLOW, async () => {
  const cases: [Dict, { state: string; account: string | null }][] = [
    [FIXTURE.answers.authenticated as Dict, { state: "authenticated", account: "Sample plan" }],
    [FIXTURE.answers.unauthenticated as Dict, { state: "unauthenticated", account: null }],
    [FIXTURE.answers.notRequired as Dict, { state: "notRequired", account: null }],
    [FIXTURE.answers.unknown as Dict, { state: "unknown", account: null }],
  ];
  for (const [answer, want] of cases) {
    const { status, log } = await statusFor(answer);
    expect(status, JSON.stringify(answer)).toEqual(want);
    expect(sent(log, "auth/status").map((m) => m.params ?? {})).toEqual([
      FIXTURE.requests.authStatus.params,
    ]);
  }

  const label = (text: string, active?: boolean) =>
    active === undefined ? { label: text } : { label: text, active };
  const accounts = async (list: Dict[]) =>
    (await statusFor({ state: "authenticated", accounts: list })).status.account;

  expect(await accounts([label("Fake first", false), label("Fake second", true)])).toBe(
    "Fake second",
  );
  expect(await accounts([label("Fake first"), label("Fake second")])).toBe("Fake first");
  expect(await accounts([])).toBeNull();

  const exact = "a".repeat(200);
  expect(await accounts([label(exact, true)])).toBe(exact);
  const long = await accounts([label("b".repeat(201), true)]);
  expect([...(long ?? "")].length).toBeLessThanOrEqual(200);
  expect(long?.startsWith("b".repeat(190))).toBe(true);

  const hidden = await accounts([label("Fake\u202Eplan\u0007", true)]);
  expect(hidden).not.toBeNull();
  expect(hidden).not.toContain("\u202E");
  expect(hidden).not.toContain("\u0007");
  expect(hidden).toContain("Fake");
  expect(hidden).toContain("plan");
});

test("undeclared_status_answers_not_declared", SLOW, async () => {
  const { status, log } = await statusFor(FIXTURE.answers.authenticated, PLAIN);
  expect(status).toEqual({ state: "notDeclared", account: null });
  expect(sent(log, "initialize")).toHaveLength(1);
  expect(sent(log, "auth/status")).toEqual([]);
});

test("unknown_states_read_as_unknown", SLOW, async () => {
  for (const answer of [
    FIXTURE.answers.future,
    { state: "fake_signed_in_elsewhere", accounts: [{ label: "Fake", active: true }] },
  ]) {
    const { status } = await statusFor(answer);
    expect(status.state, JSON.stringify(answer)).toBe("unknown");
  }
});

test("sign_in_authenticates_and_stops", SLOW, async () => {
  const scenario = { initialize: PLAIN, answers: { authenticate: {} } };
  const ok = accountAgent(scenario);
  let pids = watchPids();
  await signIn(ok.agent, dir, AGENT_METHOD);
  expectStopped(pids);
  const methods = received(ok.log).map((m) => m.method);
  expect(methods.indexOf("initialize")).toBeLessThan(methods.indexOf("authenticate"));
  expect(sent(ok.log, "authenticate").map((m) => (m.params as Dict).methodId)).toEqual([
    AGENT_METHOD,
  ]);

  for (const refused of ["fake-unlisted", TERMINAL_METHOD]) {
    const run = accountAgent(scenario);
    pids = watchPids();
    await expect(signIn(run.agent, dir, refused), refused).rejects.toThrow();
    expectStopped(pids);
    expect(sent(run.log, "authenticate"), refused).toEqual([]);
  }
});

test("logout_where_declared", SLOW, async () => {
  const { agent, log } = accountAgent({
    initialize: DECLARED,
    answers: { logout: FIXTURE.answers.logout },
  });
  const pids = watchPids();
  expect(await logout(agent, dir)).toEqual({ supported: true });
  expectStopped(pids);
  expect(sent(log, "logout").map((m) => m.params ?? {})).toEqual([FIXTURE.requests.logout.params]);
});

test("logout_undeclared_is_unsupported", SLOW, async () => {
  const { agent, log } = accountAgent({ initialize: PLAIN, answers: { logout: {} } });
  const pids = watchPids();
  expect(await logout(agent, dir)).toEqual({ supported: false });
  expectStopped(pids);
  expect(sent(log, "initialize")).toHaveLength(1);
  expect(sent(log, "logout")).toEqual([]);
});

test("short_lived_processes_always_stop", { timeout: 120_000 }, async () => {
  const fastStop: ConnectionDeps = { timeouts: { stopStep: 200 } };
  const answers = { "auth/status": FIXTURE.answers.authenticated, logout: {}, authenticate: {} };
  const failing = { code: -32603, message: "Fake account failure" };
  const late = 20_000;
  const cases: [string, () => Promise<unknown>][] = [
    ["status", () => authStatus(accountAgent({ initialize: DECLARED, answers }).agent, dir)],
    ["logout", () => logout(accountAgent({ initialize: DECLARED, answers }).agent, dir)],
    [
      "sign in",
      () => signIn(accountAgent({ initialize: DECLARED, answers }).agent, dir, AGENT_METHOD),
    ],
    [
      "refused sign in",
      () => signIn(accountAgent({ initialize: DECLARED, answers }).agent, dir, "fake-unlisted"),
    ],
    [
      "kept running",
      () =>
        authStatus(
          accountAgent({ initialize: DECLARED, answers, ignoreEof: true }).agent,
          dir,
          fastStop,
        ),
    ],
    [
      "initialize failed",
      () =>
        authStatus(
          accountAgent({ initialize: DECLARED, answers, errors: { initialize: failing } }).agent,
          dir,
        ),
    ],
    [
      "status failed",
      () =>
        authStatus(
          accountAgent({ initialize: DECLARED, answers, errors: { "auth/status": failing } }).agent,
          dir,
        ),
    ],
    [
      "logout failed",
      () =>
        logout(
          accountAgent({ initialize: DECLARED, answers, errors: { logout: failing } }).agent,
          dir,
        ),
    ],
    [
      "sign in failed",
      () =>
        signIn(
          accountAgent({ initialize: DECLARED, answers, errors: { authenticate: failing } }).agent,
          dir,
          AGENT_METHOD,
        ),
    ],
    [
      "initialize late",
      () =>
        authStatus(
          accountAgent({ initialize: DECLARED, answers, delayMs: { initialize: late } }).agent,
          dir,
          { timeouts: { initialize: 300 } },
        ),
    ],
    [
      "status late",
      () =>
        authStatus(
          accountAgent({ initialize: DECLARED, answers, delayMs: { "auth/status": late } }).agent,
          dir,
          { timeouts: { authStatus: 300 } } as ConnectionDeps,
        ),
    ],
    [
      "logout late",
      () =>
        logout(
          accountAgent({ initialize: DECLARED, answers, delayMs: { logout: late } }).agent,
          dir,
          { timeouts: { logout: 300 } } as ConnectionDeps,
        ),
    ],
    [
      "sign in late",
      () =>
        signIn(
          accountAgent({ initialize: DECLARED, answers, delayMs: { authenticate: late } }).agent,
          dir,
          AGENT_METHOD,
          { timeouts: { authenticate: 300 } },
        ),
    ],
  ];
  for (const [name, run] of cases) {
    const pids = watchPids();
    const began = Date.now();
    await Promise.allSettled([run()]);
    expect(Date.now() - began, name).toBeLessThan(late / 2);
    expect(pids, name).toHaveLength(1);
    expect(isAlive(pids[0] as number), name).toBe(false);
    expect(runningProcesses(), name).toBe(0);
  }

  const spawn = vi.fn(realSpawn);
  const releases = Array.from({ length: MAX_AGENT_PROCESSES }, () => acquireSlot());
  try {
    expect(releases.every((r) => r !== null)).toBe(true);
    const agent = accountAgent({ initialize: DECLARED, answers }).agent;
    const deps = { spawn: spawn as unknown as SpawnFn };
    await expect(authStatus(agent, dir, deps)).rejects.toThrow(TEXT.tooManyAgents);
    await expect(logout(agent, dir, deps)).rejects.toThrow(TEXT.tooManyAgents);
    await expect(signIn(agent, dir, AGENT_METHOD, deps)).rejects.toThrow(TEXT.tooManyAgents);
    expect(spawn).not.toHaveBeenCalled();
  } finally {
    for (const release of releases) release?.();
  }
  expect(runningProcesses()).toBe(0);
});
