import { existsSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { fileURLToPath, pathToFileURL } from "node:url";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { createAcpBackend } from "../src/acp/backend.js";
import { INITIALIZE_PARAMS } from "../src/acp/connection.js";
import { runningProcesses, setProcessReporter } from "../src/acp/processes.js";
import { MAX_AGENT_PROCESSES, STDERR_TAIL_CHARS, TEXT } from "../src/acp/types.js";
import type { AgentSession } from "../src/backend.js";
import type { StartParams } from "../src/protocol.js";

// biome-ignore lint/suspicious/noExplicitAny: events and logged messages are read loosely
type Loose = any;

const FAKE_AGENT = fileURLToPath(new URL("../../fixtures/acp/fake-agent.mjs", import.meta.url));

let dir = "";
let count = 0;
const sessions: AgentSession[] = [];
const reports: { pid: number; startMs: number; running: boolean }[] = [];

beforeEach(() => {
  dir = mkdtempSync(join(tmpdir(), "peroun-acp-sessions-"));
  reports.length = 0;
  setProcessReporter((r) => reports.push(r));
});

afterEach(async () => {
  await Promise.all(sessions.splice(0).map((s) => s.close({ quitting: true }).catch(() => {})));
  await vi.waitFor(() => expect(runningProcesses()).toBe(0), { timeout: 10_000, interval: 50 });
  setProcessReporter(null);
  rmSync(dir, { recursive: true, force: true });
});

type Open = {
  resumeId?: string;
  env?: NodeJS.ProcessEnv;
  wrapper?: string;
  name?: string;
};

type Run = {
  events: Loose[];
  session: AgentSession;
  received: () => Loose[];
  logPath: string;
};

const readLog = (path: string): Loose[] =>
  existsSync(path)
    ? readFileSync(path, "utf8")
        .split("\n")
        .filter((line) => line.trim() !== "")
        .map((line) => JSON.parse(line))
        .filter((entry) => "received" in entry)
        .map((entry) => entry.received)
    : [];

const prepare = (scenario: Loose, opts: Open = {}) => {
  count += 1;
  const logPath = join(dir, `agent-${count}.log`);
  const path = join(dir, `scenario-${count}.json`);
  writeFileSync(path, JSON.stringify({ log: logPath, ...scenario }));
  const params = {
    sessionKey: `fake-key-${count}`,
    cwd: dir,
    agent: {
      program: process.execPath,
      args: opts.wrapper ? [opts.wrapper, path] : [FAKE_AGENT, path],
      name: opts.name ?? "fake-agent",
    },
    ...(opts.resumeId === undefined ? {} : { resumeId: opts.resumeId }),
  } as unknown as StartParams;
  const backend = createAcpBackend(opts.env ? { env: opts.env } : {});
  return { logPath, params, backend };
};

const open = async (scenario: Loose = {}, opts: Open = {}): Promise<Run> => {
  const { logPath, params, backend } = prepare(scenario, opts);
  const events: Loose[] = [];
  const session = await backend.start(params, (e) => events.push(e));
  sessions.push(session);
  return { events, session, received: () => readLog(logPath), logPath };
};

const kinds = (events: Loose[]) => events.map((e) => e.kind);
const ofKind = (events: Loose[], kind: string) => events.filter((e) => e.kind === kind);
const methods = (run: Run) => run.received().map((m) => m.method);
const sleep = (ms: number) => new Promise((done) => setTimeout(done, ms));

const until = (check: () => void, timeout = 10_000) => vi.waitFor(check, { timeout, interval: 20 });
const untilKind = (run: Run, kind: string, n = 1, timeout = 10_000) =>
  until(() => expect(ofKind(run.events, kind).length).toBeGreaterThanOrEqual(n), timeout);

const wrapper = (name: string, body: string) => {
  const path = join(dir, `${name}.mjs`);
  writeFileSync(
    path,
    `${body}\nawait import(${JSON.stringify(pathToFileURL(FAKE_AGENT).href)});\n`,
  );
  return path;
};

const alive = (pid: number) => {
  try {
    process.kill(pid, 0);
    return true;
  } catch {
    return false;
  }
};

describe("opening", () => {
  it("start_answers_after_initialize", async () => {
    const run = await open({ delayMs: { "session/new": 1_000 } });
    const init = run.received().find((m) => m.method === "initialize");
    expect(init).toBeDefined();
    expect(init.params).toEqual(INITIALIZE_PARAMS(init.params.clientInfo.version));
    expect(ofKind(run.events, "ready")).toHaveLength(0);
    await untilKind(run, "ready");
    for (const e of run.events) expect(JSON.stringify(e)).not.toMatch(/"pid"/);
  });

  it("new_session_sends_folder_and_no_servers", async () => {
    const run = await open();
    await untilKind(run, "ready");
    const created = run.received().filter((m) => m.method === "session/new");
    expect(created).toHaveLength(1);
    expect(created[0].params).toEqual({ cwd: dir, mcpServers: [] });
  });

  it("ready_carries_agent_and_features", async () => {
    const fixtures = join(fileURLToPath(new URL("../../fixtures/acp/scenarios/", import.meta.url)));
    const read = (name: string) => JSON.parse(readFileSync(join(fixtures, name), "utf8"));
    const offered = await open({ ...read("initialize.json"), ...read("session.json") });
    await untilKind(offered, "ready");
    const ready = ofKind(offered.events, "ready")[0];
    expect(ready).toMatchObject({
      kind: "ready",
      agentSessionId: "alpha-1",
      permissionMode: "ask",
      cwd: dir,
      mcpServers: [],
      slashCommands: [],
      agent: { name: "beta-agent", version: "9.9.9" },
    });
    expect([...ready.features].sort()).toEqual(["agentModes", "options"]);

    const plain = await open();
    await untilKind(plain, "ready");
    const second = ofKind(plain.events, "ready")[0];
    expect(second).toMatchObject({ agentSessionId: "s-1", permissionMode: "" });
    expect(second.agent).toEqual({ name: "fake-agent", version: "0.0.1" });
    expect(second.features).toEqual(["images"]);

    const anonymous = await open(
      {
        initialize: { protocolVersion: 1, agentCapabilities: {}, authMethods: [], agentInfo: null },
      },
      { name: "launch-name" },
    );
    await untilKind(anonymous, "ready");
    const third = ofKind(anonymous.events, "ready")[0];
    expect(third.agent).toEqual({ name: "launch-name", version: "" });
    expect(third.features).toEqual([]);

    const nameOnly = await open({
      initialize: { protocolVersion: 1, agentInfo: { name: "gamma-agent", version: null } },
    });
    await untilKind(nameOnly, "ready");
    expect(ofKind(nameOnly.events, "ready")[0].agent).toEqual({ name: "gamma-agent", version: "" });
  });

  it("resume_uses_load_then_resume_then_new", async () => {
    const loads = await open({}, { resumeId: "alpha-old" });
    await untilKind(loads, "ready");
    const load = loads.received().filter((m) => m.method === "session/load");
    expect(load).toHaveLength(1);
    expect(load[0].params).toEqual({ sessionId: "alpha-old", cwd: dir, mcpServers: [] });
    expect(methods(loads)).not.toContain("session/new");
    expect(methods(loads)).not.toContain("session/resume");
    expect(ofKind(loads.events, "ready")[0].agentSessionId).toBe("alpha-old");
    expect(ofKind(loads.events, "notice")).toEqual([]);

    const resumes = await open(
      {
        initialize: {
          protocolVersion: 1,
          agentCapabilities: { loadSession: false, sessionCapabilities: { resume: {} } },
        },
      },
      { resumeId: "alpha-old" },
    );
    await untilKind(resumes, "ready");
    const resume = resumes.received().filter((m) => m.method === "session/resume");
    expect(resume).toHaveLength(1);
    expect(resume[0].params).toEqual({ sessionId: "alpha-old", cwd: dir, mcpServers: [] });
    expect(methods(resumes)).not.toContain("session/load");
    expect(methods(resumes)).not.toContain("session/new");
    expect(ofKind(resumes.events, "ready")[0].agentSessionId).toBe("alpha-old");

    const fresh = await open(
      { initialize: { protocolVersion: 1, agentCapabilities: { loadSession: false } } },
      { resumeId: "alpha-old" },
    );
    await untilKind(fresh, "ready");
    expect(methods(fresh)).toContain("session/new");
    expect(methods(fresh)).not.toContain("session/load");
    expect(methods(fresh)).not.toContain("session/resume");
    expect(ofKind(fresh.events, "notice")).toContainEqual({
      kind: "notice",
      text: TEXT.cannotReopen,
    });
    expect(ofKind(fresh.events, "ready")[0].agentSessionId).toBe("s-1");
  });

  it("load_replays_history_as_events", async () => {
    const scenarios = fileURLToPath(new URL("../../fixtures/acp/scenarios/", import.meta.url));
    const history = JSON.parse(readFileSync(join(scenarios, "history.json"), "utf8"));
    const run = await open(history, { resumeId: "alpha-old" });
    await untilKind(run, "ready");
    const at = run.events.findIndex((e) => e.kind === "ready");
    const before = run.events.slice(0, at);
    expect(kinds(run.events)).not.toContain("textDelta");
    expect(kinds(before)).toEqual([
      "userMessage",
      "assistantMessage",
      "assistantMessage",
      "toolResult",
      "assistantMessage",
    ]);
    expect(before[0]).toMatchObject({ kind: "userMessage", text: "List the files in alpha" });
    const texts = (e: Loose) =>
      e.blocks
        .filter((b: Loose) => b.type === "text")
        .map((b: Loose) => b.text)
        .join("");
    expect(texts(before[1])).toBe("There are two files.");
    expect(before[2].messageId).toBe("acp-tool-t-1");
    expect(before[2].blocks).toEqual([
      {
        type: "toolUse",
        id: "t-1",
        name: "Read",
        input: { title: "Read /tmp/alpha/one.txt", kind: "read", file_path: "/tmp/alpha/one.txt" },
      },
    ]);
    expect(before[3]).toEqual({
      kind: "toolResult",
      toolUseId: "t-1",
      text: "fake contents",
      isError: false,
    });
    expect(texts(before[4])).toBe("Done.");
    expect(before[4].messageId).not.toBe(before[1].messageId);
  });
});

describe("closing", () => {
  it("close_uses_session_close_when_offered", async () => {
    const offered = await open();
    await untilKind(offered, "ready");
    const pid = reports.find((r) => r.running)?.pid;
    expect(pid).toBeDefined();
    await offered.session.close();
    sessions.splice(sessions.indexOf(offered.session), 1);
    const closes = offered.received().filter((m) => m.method === "session/close");
    expect(closes).toHaveLength(1);
    expect(closes[0].params).toEqual({ sessionId: "s-1" });
    await until(() =>
      expect(reports).toContainEqual(expect.objectContaining({ pid, running: false })),
    );
    expect(offered.events.at(-1)?.kind).toBe("closed");
    await offered.session.close();
    expect(ofKind(offered.events, "closed")).toHaveLength(1);

    reports.length = 0;
    const plain = await open({
      initialize: { protocolVersion: 1, agentCapabilities: { loadSession: false } },
    });
    await untilKind(plain, "ready");
    const plainPid = reports.find((r) => r.running)?.pid;
    await plain.session.close();
    sessions.splice(sessions.indexOf(plain.session), 1);
    expect(methods(plain)).not.toContain("session/close");
    await until(() =>
      expect(reports).toContainEqual(expect.objectContaining({ pid: plainPid, running: false })),
    );
  });

  it("quit_skips_session_close_and_stops_within_3_s", async () => {
    const scenario = { ignoreEof: true, delayMs: { "session/close": 5_000 } };
    const runs = await Promise.all([open(scenario), open(scenario), open(scenario)]);
    for (const run of runs) await untilKind(run, "ready");
    const pids = reports.filter((r) => r.running).map((r) => r.pid);
    expect(pids).toHaveLength(3);
    const started = Date.now();
    await Promise.all(runs.map((run) => run.session.close({ quitting: true })));
    await until(() => {
      for (const pid of pids) {
        expect(reports).toContainEqual(expect.objectContaining({ pid, running: false }));
        expect(alive(pid)).toBe(false);
      }
    }, 3_000);
    expect(Date.now() - started).toBeLessThan(3_000);
    for (const run of runs) expect(methods(run)).not.toContain("session/close");
  });

  it("sixteen_sessions_at_most", async () => {
    expect(MAX_AGENT_PROCESSES).toBe(16);
    const runs = await Promise.all(Array.from({ length: 16 }, () => open()));
    for (const run of runs) await untilKind(run, "ready");
    expect(runningProcesses()).toBe(16);
    const started = reports.filter((r) => r.running).length;
    const { logPath, params, backend } = prepare({});
    await expect(backend.start(params, () => {})).rejects.toThrow(TEXT.tooManyAgents);
    await sleep(300);
    expect(runningProcesses()).toBe(16);
    expect(reports.filter((r) => r.running)).toHaveLength(started);
    expect(existsSync(logPath)).toBe(false);
  }, 30_000);

  it("a_crash_mid_turn_closes_the_session", async () => {
    const afterAnswer = await open({ exitOn: "session/prompt" });
    await untilKind(afterAnswer, "ready");
    await afterAnswer.session.prompt("Fake question");
    await untilKind(afterAnswer, "closed");
    const tail = kinds(afterAnswer.events).filter((k) =>
      ["turnEnd", "error", "closed"].includes(k),
    );
    expect(tail).toEqual(["turnEnd", "error", "closed"]);
    expect(ofKind(afterAnswer.events, "error")[0].message).toBe(TEXT.exited(3));

    const crashing = wrapper(
      "crash-on-prompt",
      `process.stdin.on("data", (c) => { if (c.toString().includes('"session/prompt"')) process.exit(3); });`,
    );
    const midTurn = await open({ turn: [{ delayMs: 60_000 }] }, { wrapper: crashing });
    await untilKind(midTurn, "ready");
    await midTurn.session.prompt("Fake question");
    await untilKind(midTurn, "closed");
    const ending = midTurn.events.filter((e) => ["turnEnd", "error", "closed"].includes(e.kind));
    expect(kinds(ending)).toEqual(["turnEnd", "error", "closed"]);
    expect(ending[0].isError).toBe(true);
    expect(ending[1].message).toBe(TEXT.exited(3));
    expect(midTurn.events.at(-1)?.kind).toBe("closed");
  });

  it("the_ending_error_carries_the_agent_output", async () => {
    const noisy = await open({ stderr: 5_000, exitOn: "session/prompt" });
    await untilKind(noisy, "ready");
    await noisy.session.prompt("Fake question");
    await untilKind(noisy, "closed");
    const error = ofKind(noisy.events, "error")[0];
    expect(STDERR_TAIL_CHARS).toBe(2_000);
    expect(error.output).toBe("e".repeat(2_000));

    const quiet = await open({ exitOn: "session/prompt" });
    await untilKind(quiet, "ready");
    await quiet.session.prompt("Fake question");
    await untilKind(quiet, "closed");
    expect(ofKind(quiet.events, "error")[0].output).toBeUndefined();

    const echoing = wrapper(
      "echo-token",
      'process.stderr.write("fake output with token " + process.env.ALPHA_TOKEN + " again\\n");',
    );
    const secret = await open(
      {
        exitOn: "session/prompt",
        errors: { "session/prompt": { code: -32603, message: "Fake failure secret-token-x" } },
      },
      {
        wrapper: echoing,
        env: { PATH: process.env.PATH ?? "", ALPHA_TOKEN: "secret-token-x" },
      },
    );
    await untilKind(secret, "ready");
    await secret.session.prompt("Fake question");
    await untilKind(secret, "closed");
    const masked = ofKind(secret.events, "error")[0];
    expect(masked.output).toContain("fake output with token");
    expect(masked.output).not.toContain("secret-token-x");
    expect(ofKind(secret.events, "turnEnd")[0].isError).toBe(true);
    for (const e of secret.events) expect(JSON.stringify(e)).not.toContain("secret-token-x");
  });
});
