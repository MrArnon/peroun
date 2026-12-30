import { execFileSync } from "node:child_process";
import { EventEmitter } from "node:events";
import { mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join } from "node:path";
import { PassThrough, Writable } from "node:stream";
import { fileURLToPath } from "node:url";
import { afterAll, afterEach, expect, it, vi } from "vitest";
import {
  type AgentConnection,
  type ConnectionDeps,
  checkVersion,
  INITIALIZE_PARAMS,
  openAgent,
  RpcError,
  type SpawnFn,
} from "../src/acp/connection.js";
import { type ProcessReport, runningProcesses, setProcessReporter } from "../src/acp/processes.js";
import {
  MAX_AGENT_PROCESSES,
  MAX_MALFORMED_LINES,
  MAX_MESSAGE_BYTES,
  MAX_RPC_ERROR_CHARS,
  STDERR_RING_BYTES,
  TEXT,
} from "../src/acp/types.js";

const unix = process.platform !== "win32";
const fakeAgent = join(
  dirname(fileURLToPath(import.meta.url)),
  "../../fixtures/acp/fake-agent.mjs",
);
const SECRET = "secret-token-x";
const FAST: ConnectionDeps = { timeouts: { stopStep: 100 } };

const dirs: string[] = [];
const open: AgentConnection[] = [];
afterEach(async () => {
  setProcessReporter(null);
  vi.restoreAllMocks();
  await Promise.all(open.splice(0).map((c) => c.stop()));
});
afterAll(() => {
  for (const d of dirs) rmSync(d, { recursive: true, force: true });
});

const folder = () => {
  const d = mkdtempSync(join(tmpdir(), "peroun-acp-conn-"));
  dirs.push(d);
  return d;
};
const scenario = (dir: string, value: object) => {
  const path = join(dir, "scenario.json");
  writeFileSync(path, JSON.stringify(value));
  return path;
};
const baseEnv = (): NodeJS.ProcessEnv => {
  const env = { ...process.env };
  delete env.NODE_OPTIONS;
  return env;
};
const tick = () => new Promise((done) => setImmediate(done));
const sleep = (ms: number) => new Promise((done) => setTimeout(done, ms));
async function waitFor(check: () => boolean, ms = 5_000): Promise<void> {
  const until = Date.now() + ms;
  while (!check()) {
    if (Date.now() > until) throw new Error("condition not met in time");
    await sleep(20);
  }
}
const alive = (pid: number) => {
  try {
    process.kill(pid, 0);
    return true;
  } catch {
    return false;
  }
};
const logLines = (path: string): Record<string, unknown>[] => {
  try {
    return readFileSync(path, "utf8")
      .split("\n")
      .filter(Boolean)
      .map((l) => JSON.parse(l));
  } catch {
    return [];
  }
};

type Started = { conn: AgentConnection; ended: Promise<string> };
const track = (conn: AgentConnection): Started => {
  open.push(conn);
  return { conn, ended: new Promise((done) => conn.onExit(done)) };
};
function startFake(
  value: object,
  env: NodeJS.ProcessEnv = baseEnv(),
  deps: ConnectionDeps = FAST,
): Started & { dir: string } {
  const dir = folder();
  const launch = {
    program: process.execPath,
    args: [fakeAgent, scenario(dir, value)],
    name: "fake",
  };
  return { ...track(openAgent(launch, dir, env, deps)), dir };
}
const initialize = (conn: AgentConnection) =>
  conn.request("initialize", INITIALIZE_PARAMS("0.9.0"), 10_000);

let nextFakePid = 2_000_000_000;
class FakeChild extends EventEmitter {
  readonly pid = nextFakePid++;
  readonly stdout = new PassThrough();
  readonly stderr = new PassThrough();
  readonly written: string[] = [];
  readonly stdin: Writable;
  exitCode: number | null = null;
  signalCode: NodeJS.Signals | null = null;
  constructor() {
    super();
    this.stdin = new Writable({
      write: (chunk: Buffer, _enc, cb) => {
        this.written.push(chunk.toString("utf8"));
        cb();
      },
    });
    this.stdin.on("finish", () => setImmediate(() => this.exit(0, null)));
    for (const stream of [this.stdin, this.stdout, this.stderr]) stream.on("error", () => {});
    setImmediate(() => this.emit("spawn"));
  }
  kill(signal: NodeJS.Signals = "SIGTERM") {
    setImmediate(() => this.exit(null, signal));
    return true;
  }
  exit(code: number | null, signal: NodeJS.Signals | null) {
    if (this.exitCode !== null || this.signalCode !== null) return;
    this.exitCode = code;
    this.signalCode = signal;
    this.emit("exit", code, signal);
    this.stdout.end();
    this.stderr.end();
    setImmediate(() => this.emit("close", code, signal));
  }
  sent(): Record<string, unknown>[] {
    return this.written
      .join("")
      .split("\n")
      .filter(Boolean)
      .map((l) => JSON.parse(l));
  }
}
function fakeSpawner() {
  const children: FakeChild[] = [];
  const spawn = vi.fn(() => {
    const child = new FakeChild();
    children.push(child);
    return child;
  });
  return { children, spawn, asSpawn: spawn as unknown as SpawnFn };
}
const FAKE_PROGRAM = "/tmp/alpha/not-a-real-agent";
function startWithFake(env: NodeJS.ProcessEnv = { PATH: "/usr/bin" }) {
  const fake = fakeSpawner();
  const deps: ConnectionDeps = { ...FAST, spawn: fake.asSpawn, platform: "linux" };
  const started = track(
    openAgent({ program: FAKE_PROGRAM, args: ["--acp"], name: "fake" }, "/tmp/alpha", env, deps),
  );
  const child = fake.children[0] as FakeChild;
  const notes: unknown[] = [];
  started.conn.onNotification((method, params) => notes.push({ method, params }));
  return { ...started, child, notes, fake };
}
const line = (value: object) => `${JSON.stringify({ jsonrpc: "2.0", ...value })}\n`;
const update = (text: string) => ({ method: "session/update", params: { text } });

it("reads_split_joined_and_crlf_lines", async () => {
  const { conn, child, notes } = startWithFake();
  await tick();
  const one = Buffer.from(line(update("héllo ✓ one")));
  const mark = one.indexOf(Buffer.from("✓"));
  child.stdout.write(one.subarray(0, 10));
  await tick();
  child.stdout.write(one.subarray(10, mark + 1));
  await tick();
  child.stdout.write(one.subarray(mark + 1));
  child.stdout.write(line(update("two")) + line(update("three")));
  child.stdout.write(line(update("four")).replace("\n", "\r\n"));
  await tick();
  await tick();
  expect(notes).toEqual(["héllo ✓ one", "two", "three", "four"].map(update));

  const asked = conn.request("x/ask", { q: 1 }, null);
  const again = conn.request("x/ask", { q: 2 }, null);
  await tick();
  const sent = child.sent();
  expect(child.written.join("").endsWith("\n")).toBe(true);
  expect(sent).toMatchObject([
    { jsonrpc: "2.0", method: "x/ask", params: { q: 1 } },
    { jsonrpc: "2.0", method: "x/ask", params: { q: 2 } },
  ]);
  const [first, second] = sent.map((m) => m.id as number);
  expect(Number.isInteger(first)).toBe(true);
  expect(second).toBeGreaterThan(first as number);
  const answer = Buffer.from(line({ id: first, result: { ok: true } }).replace("\n", "\r\n"));
  child.stdout.write(answer.subarray(0, 7));
  await tick();
  child.stdout.write(answer.subarray(7));
  child.stdout.write(line({ id: second, result: { ok: 2 } }));
  await expect(asked).resolves.toEqual({ ok: true });
  await expect(again).resolves.toEqual({ ok: 2 });
  expect(conn.counts).toEqual({ malformed: 0, unknownIds: 0, droppedNotifications: 0 });
});

it("oversized_lines_stop_the_agent_before_they_are_kept", async () => {
  let largest = 0;
  const concat = Buffer.concat;
  vi.spyOn(Buffer, "concat").mockImplementation((list, total) => {
    const out = concat(list, total);
    largest = Math.max(largest, out.length);
    return out;
  });
  const { child, ended } = startWithFake();
  let reason: string | null = null;
  void ended.then((r) => {
    reason = r;
  });
  await tick();
  const mib = Buffer.alloc(1_048_576, 0x61);
  let delivered = 0;
  while (delivered + mib.length <= MAX_MESSAGE_BYTES) {
    child.stdout.write(mib);
    delivered += mib.length;
    await tick();
  }
  expect(delivered).toBe(MAX_MESSAGE_BYTES);
  await tick();
  expect(reason).toBeNull();
  child.stdout.write(Buffer.from("a"));
  await expect(ended).resolves.toBe(TEXT.messageTooLarge);
  if (!child.stdout.writableEnded && !child.stdout.destroyed) child.stdout.write(mib);
  await tick();
  expect(reason).toBe(TEXT.messageTooLarge);
  expect(largest).toBeLessThanOrEqual(MAX_MESSAGE_BYTES);

  const exact = startWithFake();
  await tick();
  const head = '{"jsonrpc":"2.0","method":"session/update","params":{"text":"';
  const tail = '"}}';
  const fill = MAX_MESSAGE_BYTES - head.length - tail.length;
  const big = Buffer.from(head + "b".repeat(fill) + tail);
  expect(big.length).toBe(MAX_MESSAGE_BYTES);
  for (let at = 0; at < big.length; at += mib.length) {
    exact.child.stdout.write(big.subarray(at, at + mib.length));
    await tick();
  }
  exact.child.stdout.write("\n");
  await waitFor(() => exact.notes.length === 1);
  const got = exact.notes[0] as { params: { text: string } };
  expect(got.params.text.length).toBe(fill);
}, 20_000);

it("invalid_utf8_and_non_objects_are_counted", async () => {
  const { child, notes, conn } = startWithFake();
  await tick();
  child.stdout.write(Buffer.from([0xff, 0xfe, 0x20, 0x78, 0x0a]));
  child.stdout.write("[1]\n");
  child.stdout.write('"x"\n');
  child.stdout.write('{"jsonrpc":"1.0","method":"session/update","params":{"text":"old"}}\n');
  child.stdout.write("\n\r\n");
  child.stdout.write(line(update("after")));
  await waitFor(() => notes.length === 1);
  expect(notes).toEqual([update("after")]);
  expect(conn.counts.malformed).toBe(4);
});

it("a_hundred_malformed_lines_stop_the_agent", async () => {
  const { child, conn, ended } = startWithFake();
  let reason: string | null = null;
  void ended.then((r) => {
    reason = r;
  });
  await tick();
  child.stdout.write("not json at all\n".repeat(MAX_MALFORMED_LINES - 1));
  await tick();
  await tick();
  expect(conn.counts.malformed).toBe(99);
  expect(reason).toBeNull();
  child.stdout.write("[1]\n");
  await expect(ended).resolves.toBe(TEXT.malformed);
});

it("unknown_response_ids_are_dropped", async () => {
  const { child, conn, ended, notes } = startWithFake();
  let reason: string | null = null;
  void ended.then((r) => {
    reason = r;
  });
  const asked = conn.request("x/ask", {}, null);
  let settled = false;
  void asked.then(() => {
    settled = true;
  });
  await tick();
  const id = child.sent()[0]?.id as number;
  child.stdout.write(line({ id: id + 1_000, result: { wrong: true } }));
  child.stdout.write(line({ id: "never-sent", error: { code: -32603, message: "fake" } }));
  await tick();
  await tick();
  expect(conn.counts.unknownIds).toBe(2);
  expect(conn.counts.malformed).toBe(0);
  expect(settled).toBe(false);
  expect(reason).toBeNull();
  expect(notes).toEqual([]);
  child.stdout.write(line({ id, result: { right: true } }));
  await expect(asked).resolves.toEqual({ right: true });
});

it("agent_requests_get_method_not_found_by_default", async () => {
  const dir = folder();
  const log = join(dir, "fake-agent.log");
  const methods = ["fs/read_text_file", "terminal/create", "elicitation/create", "x/unknown"];
  const { conn } = startFake({ log, requests: methods.map((method) => ({ method, params: {} })) });
  await initialize(conn);
  const answers = () =>
    logLines(log)
      .map((l) => l.received as { id?: unknown; error?: { code: number } } | undefined)
      .filter((m) => typeof m?.id === "string" && (m.id as string).startsWith("fake-"));
  await waitFor(() => answers().length === methods.length);
  for (const answer of answers()) expect(answer?.error?.code).toBe(-32601);
});

it("requests_time_out", async () => {
  const { conn } = startFake({ delayMs: { "session/new": 500 } });
  await initialize(conn);
  const started = performance.now();
  await expect(
    conn.request("session/new", { cwd: "/tmp/alpha", mcpServers: [] }, 100),
  ).rejects.toThrow(TEXT.notInTime("session/new"));
  expect(performance.now() - started).toBeLessThan(450);
  await sleep(700);
  expect(conn.counts.unknownIds).toBe(1);
  await expect(initialize(conn)).resolves.toMatchObject({ protocolVersion: 1 });
});

it("a_full_pipe_stops_the_agent", async () => {
  const { conn, ended } = startFake({ noRead: true });
  await initialize(conn);
  await sleep(100);
  const chunk = "z".repeat(1_048_576);
  const pending: Promise<unknown>[] = [];
  let over = false;
  conn.onExit(() => {
    over = true;
  });
  const started = performance.now();
  for (let n = 0; n < 24 && !over; n++) pending.push(conn.request("x/fill", { chunk }, null));
  expect(performance.now() - started).toBeLessThan(2_000);
  await expect(ended).resolves.toBe(TEXT.stoppedReading);
  const results = await Promise.allSettled(pending);
  expect(results.every((r) => r.status === "rejected")).toBe(true);
}, 15_000);

it("stderr_is_kept_to_its_ring", async () => {
  const { conn } = startFake({ stderr: 1_000_000 });
  await initialize(conn);
  await waitFor(() => conn.stderrTail(STDERR_RING_BYTES * 2).length === STDERR_RING_BYTES);
  await conn.stop();
  expect(conn.stderrTail(STDERR_RING_BYTES * 2)).toBe("e".repeat(STDERR_RING_BYTES));

  const fake = startWithFake();
  await tick();
  fake.child.stderr.write("a".repeat(STDERR_RING_BYTES));
  fake.child.stderr.write("b".repeat(10));
  await tick();
  await tick();
  const ring = fake.conn.stderrTail(STDERR_RING_BYTES * 2);
  expect(ring.length).toBe(STDERR_RING_BYTES);
  expect(ring.startsWith("a")).toBe(true);
  expect(ring.endsWith("b".repeat(10))).toBe(true);
  expect(fake.conn.stderrTail(4)).toBe("bbbb");
}, 15_000);

it("the_stderr_tail_is_masked", async () => {
  const { conn, child } = startWithFake({ PATH: "/usr/bin", ALPHA_TOKEN: SECRET });
  await tick();
  const noise = (n: number) => "fake noise\n".repeat(Math.ceil(n / 11)).slice(0, n);
  const head = Buffer.from(noise(3_000) + SECRET + noise(1_877) + SECRET.slice(0, 6));
  const rest = Buffer.concat([
    Buffer.from(SECRET.slice(6)),
    Buffer.from([0x07, 0xff]),
    Buffer.from(noise(98)),
  ]);
  child.stderr.write(head);
  await tick();
  child.stderr.write(rest);
  await tick();
  await tick();
  const tail = conn.stderrTail(2_000);
  expect(tail).not.toContain(SECRET);
  for (let at = 0; at + 8 <= SECRET.length; at++) {
    expect(tail).not.toContain(SECRET.slice(at, at + 8));
  }
  expect(tail).toContain("…");
  expect(tail).not.toContain("\x07");
  expect(tail).toContain("\uFFFD");
  expect(tail.length).toBeLessThanOrEqual(2_000);
});

it("agent_errors_are_cut_and_masked", async () => {
  const whole = "fake ".repeat(MAX_RPC_ERROR_CHARS / 5);
  const errors = {
    "x/whole": { code: -32603, message: whole },
    "x/long": { code: -32603, message: `${whole}x` },
    "x/secret": { code: -32001, message: `Fake failure with ${SECRET} inside` },
  };
  const { conn } = startFake({ errors }, { ...baseEnv(), ALPHA_TOKEN: SECRET });
  await initialize(conn);
  const failure = async (method: string) => {
    try {
      await conn.request(method, {}, 5_000);
    } catch (e) {
      return e as RpcError;
    }
    throw new Error(`${method} did not fail`);
  };
  const kept = await failure("x/whole");
  expect(kept).toBeInstanceOf(RpcError);
  expect(kept.code).toBe(-32603);
  expect(kept.message).toBe(whole);
  const cut = await failure("x/long");
  expect(cut.message).toBe(whole);
  expect(cut.message.length).toBe(MAX_RPC_ERROR_CHARS);
  const masked = await failure("x/secret");
  expect(masked.code).toBe(-32001);
  expect(masked.message).toBe("Fake failure with … inside");
});

it("agents_get_loader_variables_back", async () => {
  const dir = folder();
  const log = join(dir, "fake-agent.log");
  const env = {
    ...baseEnv(),
    PEROUN_AGENT_ENV_NODE_OPTIONS: "--no-warnings",
    PEROUN_AGENT_ENV_NOT_A_LOADER: "fake-value",
  };
  const { conn } = startFake({ log, logEnv: true }, env);
  await initialize(conn);
  const seen = logLines(log)[0]?.env as Record<string, string>;
  expect(seen.NODE_OPTIONS).toBe("--no-warnings");
  expect(Object.keys(seen).filter((k) => k.startsWith("PEROUN_AGENT_ENV_"))).toEqual([]);
});

it.runIf(unix)(
  "stop_closes_input_then_terms_then_kills",
  async () => {
    const stopped = async (value: object) => {
      const { conn, ended } = startFake(value, baseEnv(), {});
      await initialize(conn);
      const started = performance.now();
      await conn.stop();
      return { reason: await ended, ms: performance.now() - started };
    };
    const [atEof, atTerm, atKill] = await Promise.all([
      stopped({}),
      stopped({ ignoreEof: true }),
      stopped({ ignoreEof: true, ignoreTerm: true }),
    ]);
    expect(atEof.reason).toBe(TEXT.exited(0));
    expect(atTerm.reason).toBe(TEXT.signalled("SIGTERM"));
    expect(atKill.reason).toBe(TEXT.signalled("SIGKILL"));
    for (const r of [atEof, atTerm, atKill]) expect(r.ms).toBeLessThan(3_000);
    expect(atTerm.ms).toBeGreaterThanOrEqual(900);
    expect(atKill.ms).toBeGreaterThanOrEqual(1_900);
  },
  15_000,
);

it.runIf(unix)("the_agent_leads_its_own_group", async () => {
  const { conn } = startFake({});
  await initialize(conn);
  const pid = conn.pid as number;
  const pgid = Number(
    execFileSync("ps", ["-o", "pgid=", "-p", String(pid)], { encoding: "utf8" }).trim(),
  );
  expect(pgid).toBe(pid);
});

it.runIf(unix)(
  "children_end_with_the_group",
  async () => {
    const dir = folder();
    const log = join(dir, "fake-agent.log");
    const { conn } = startFake({ child: true, log });
    await initialize(conn);
    await waitFor(() => logLines(log).some((l) => typeof l.child === "number"));
    const childPid = logLines(log).find((l) => typeof l.child === "number")?.child as number;
    expect(alive(childPid)).toBe(true);
    try {
      await conn.stop();
      await waitFor(() => !alive(childPid), 3_000);
    } finally {
      if (alive(childPid)) process.kill(childPid, "SIGKILL");
    }
  },
  15_000,
);

const missingProgram = () =>
  join(folder(), process.platform === "win32" ? "no-such-agent.exe" : "no-such-agent");

it("pid_is_reported", async () => {
  const reports: ProcessReport[] = [];
  setProcessReporter((r) => reports.push(r));
  const startMs = 1_700_000_000_000;
  const { conn } = startFake({}, baseEnv(), { ...FAST, now: () => startMs });
  await initialize(conn);
  const pid = conn.pid as number;
  expect(typeof pid).toBe("number");
  expect(alive(pid)).toBe(true);
  const mine = () => reports.filter((r) => r.pid === pid);
  expect(mine()).toEqual([{ pid, startMs, running: true }]);
  await conn.stop();
  await waitFor(() => mine().length === 2);
  expect(mine()[1]).toEqual({ pid, startMs, running: false });

  const dir = folder();
  const missing = track(
    openAgent({ program: missingProgram(), args: [], name: "fake" }, dir, baseEnv(), FAST),
  );
  await expect(missing.ended).resolves.toBe(TEXT.couldNotStart("ENOENT"));
  expect(missing.conn.pid).toBeNull();
  expect(reports.filter((r) => r.pid !== pid)).toEqual([]);
});

it("the_seventeenth_agent_is_refused", async () => {
  const fake = fakeSpawner();
  const deps: ConnectionDeps = { ...FAST, spawn: fake.asSpawn, platform: "linux" };
  const launch = { program: FAKE_PROGRAM, args: ["--acp", "two words"], name: "fake" };
  expect(runningProcesses()).toBe(0);
  const conns: Started[] = [];
  for (let n = 0; n < MAX_AGENT_PROCESSES; n++) {
    conns.push(track(openAgent(launch, "/tmp/alpha", { PATH: "/usr/bin" }, deps)));
  }
  expect(fake.spawn).toHaveBeenCalledTimes(MAX_AGENT_PROCESSES);
  expect(fake.spawn).toHaveBeenCalledWith(
    FAKE_PROGRAM,
    ["--acp", "two words"],
    expect.objectContaining({
      shell: false,
      cwd: "/tmp/alpha",
      stdio: ["pipe", "pipe", "pipe"],
      windowsHide: true,
      detached: true,
    }),
  );
  let refused: unknown = null;
  try {
    track(openAgent(launch, "/tmp/alpha", { PATH: "/usr/bin" }, deps));
  } catch (e) {
    refused = e;
  }
  expect(refused).toBeInstanceOf(RpcError);
  expect((refused as RpcError).code).toBe(-32000);
  expect((refused as RpcError).message).toBe(TEXT.tooManyAgents);
  expect(fake.spawn).toHaveBeenCalledTimes(MAX_AGENT_PROCESSES);

  await conns[0]?.conn.stop();
  await waitFor(() => runningProcesses() < MAX_AGENT_PROCESSES);
  track(openAgent(launch, "/tmp/alpha", { PATH: "/usr/bin" }, deps));
  expect(fake.spawn).toHaveBeenCalledTimes(MAX_AGENT_PROCESSES + 1);
});

it("agent_output_is_never_logged", async () => {
  const captured: string[] = [];
  const capture = (chunk: unknown) => {
    captured.push(Buffer.isBuffer(chunk) ? chunk.toString("latin1") : String(chunk));
    return true;
  };
  vi.spyOn(process.stdout, "write").mockImplementation(capture);
  vi.spyOn(process.stderr, "write").mockImplementation(capture);
  for (const level of ["log", "error", "warn", "info", "debug"] as const) {
    vi.spyOn(console, level).mockImplementation((...parts: unknown[]) => {
      captured.push(parts.map(String).join(" "));
    });
  }
  const raw = [
    `not json ${SECRET}\n`,
    `["${SECRET}"]\n`,
    `{"jsonrpc":"1.0","method":"x/old","params":{"secret":"${SECRET}"}}\n`,
  ];
  const { conn } = startFake({ stderr: 1_000, raw }, { ...baseEnv(), ALPHA_TOKEN: SECRET });
  await initialize(conn);
  await waitFor(() => conn.counts.malformed === 3);
  await waitFor(() => conn.stderrTail(2_000).length === 1_000);
  await conn.stop();
  vi.restoreAllMocks();
  const all = captured.join("");
  expect(all).not.toContain(SECRET);
  expect(all).not.toContain("e".repeat(100));
  expect(conn.counts.malformed).toBe(3);
});

it("version_other_than_one_is_refused", () => {
  expect(checkVersion({ protocolVersion: 2 })).toBe(TEXT.version("2"));
  expect(checkVersion({ protocolVersion: 2 })).toBe(
    "This agent speaks protocol version 2; Peroun speaks 1",
  );
  expect(checkVersion({ protocolVersion: 1 })).toBeNull();
  expect(checkVersion({})).toBe(TEXT.version("unknown"));
});

it("initialize_declares_no_capabilities", () => {
  expect(INITIALIZE_PARAMS("0.9.0")).toEqual({
    protocolVersion: 1,
    clientCapabilities: {
      fs: { readTextFile: false, writeTextFile: false },
      terminal: false,
      auth: { terminal: true },
    },
    clientInfo: { name: "peroun", title: "Peroun", version: "0.9.0" },
  });
});

it("spawn_failure_is_reported", async () => {
  const before = runningProcesses();
  const dir = folder();
  const { conn, ended } = track(
    openAgent({ program: missingProgram(), args: ["--acp"], name: "fake" }, dir, baseEnv(), FAST),
  );
  await expect(ended).resolves.toBe("Could not start the agent: ENOENT");
  expect(conn.pid).toBeNull();
  await waitFor(() => runningProcesses() === before);
});
