import { EventEmitter } from "node:events";
import { mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join } from "node:path";
import { PassThrough, Writable } from "node:stream";
import { fileURLToPath } from "node:url";
import { afterAll, afterEach, expect, it } from "vitest";
import {
  type AgentConnection,
  type ConnectionDeps,
  INITIALIZE_PARAMS,
  openAgent,
  RpcError,
  type SpawnFn,
} from "../src/acp/connection.js";
import { type ProcessReport, setProcessReporter } from "../src/acp/processes.js";
import { MAX_MESSAGE_BYTES, MAX_PENDING_WRITE_BYTES, TEXT } from "../src/acp/types.js";

const FAST: ConnectionDeps = { timeouts: { stopStep: 100 } };
const fakeAgent = join(
  dirname(fileURLToPath(import.meta.url)),
  "../../fixtures/acp/fake-agent.mjs",
);

const open: AgentConnection[] = [];
const dirs: string[] = [];
afterEach(async () => {
  setProcessReporter(null);
  await Promise.all(open.splice(0).map((c) => c.stop()));
});
afterAll(() => {
  for (const d of dirs) rmSync(d, { recursive: true, force: true });
});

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

let nextPid = 2_100_000_000;
class Child extends EventEmitter {
  readonly pid = nextPid++;
  readonly stdout = new PassThrough();
  readonly stderr = new PassThrough();
  readonly stdin: Writable;
  constructor(holdInput: boolean) {
    super();
    // A held input never flushes, so its waiting bytes show in `writableLength`.
    this.stdin = new Writable({
      highWaterMark: 1,
      write: (_chunk, _enc, cb) => {
        if (!holdInput) cb();
      },
    });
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

function start(env: NodeJS.ProcessEnv = { PATH: "/usr/bin" }, holdInput = false) {
  const children: Child[] = [];
  const spawn = (() => {
    const c = new Child(holdInput);
    children.push(c);
    return c;
  }) as unknown as SpawnFn;
  const conn = openAgent({ program: "/tmp/alpha/not-real", args: [], name: "fake" }, "/tmp", env, {
    ...FAST,
    spawn,
    platform: "linux",
  });
  open.push(conn);
  const ended = new Promise<string>((done) => conn.onExit(done));
  return { conn, child: children[0] as Child, ended };
}
const line = (value: object) => `${JSON.stringify({ jsonrpc: "2.0", ...value })}\n`;
const update = (text: string) => ({ method: "session/update", params: { text } });

it("a_huge_agent_error_settles_its_request", async () => {
  const { conn, child } = start();
  const notes: unknown[] = [];
  conn.onNotification((_m, p) => notes.push(p));
  const asked = conn.request("x/ask", {}, null).catch((e: unknown) => e);
  await tick();
  child.stdout.write(line({ id: 1, error: { code: 7, message: "a1".repeat(4_000_000) } }));
  const error = await asked;
  expect(error).toBeInstanceOf(RpcError);
  expect((error as RpcError).code).toBe(7);
  expect((error as RpcError).message).not.toContain("a1a1a1a1");
  expect((error as RpcError).message.length).toBeLessThanOrEqual(500);
  child.stdout.write(line(update("after")));
  await tick();
  expect(notes).toEqual([{ text: "after" }]);
  expect(conn.counts.malformed).toBe(0);
});

it("a_secret_the_mask_bound_cuts_never_shows", async () => {
  const secret = Array.from({ length: 200 }, (_, i) => "abcdefghij"[i % 10]).join("");
  const { conn, child } = start({ PATH: "/usr/bin", ALPHA_TOKEN: secret });
  const asked = conn.request("x/ask", {}, null).catch((e: unknown) => e);
  await tick();
  child.stdout.write(line({ id: 1, error: { code: 1, message: `${secret} `.repeat(100) } }));
  const message = ((await asked) as RpcError).message;
  for (let i = 0; i + 8 <= secret.length; i++)
    expect(message).not.toContain(secret.slice(i, i + 8));
});

it("throwing_handlers_never_stop_the_reader", async () => {
  const { conn, child } = start();
  const seen: string[] = [];
  conn.onNotification((_m, p) => {
    seen.push((p as { text: string }).text);
    throw new Error("handler failed");
  });
  const reasons: string[] = [];
  conn.onExit(() => {
    throw new Error("exit handler failed");
  });
  conn.onExit((r) => reasons.push(r));
  child.stdout.write(line(update("one")) + line(update("two")));
  await tick();
  expect(seen).toEqual(["one", "two"]);
  await conn.stop();
  await waitFor(() => reasons.length === 1);
});

const sized = (bytes: number) => {
  const empty = line(update("")).length - 1;
  return line(update("x".repeat(bytes - empty))).slice(0, -1);
};

it("a_full_size_line_whose_cr_comes_late_is_read", async () => {
  const { conn, child, ended } = start();
  const notes: unknown[] = [];
  conn.onNotification((_m, p) => notes.push(p));
  const body = sized(MAX_MESSAGE_BYTES);
  expect(Buffer.byteLength(body)).toBe(MAX_MESSAGE_BYTES);
  child.stdout.write(body);
  await tick();
  child.stdout.write("\r");
  await tick();
  child.stdout.write("\n");
  await tick();
  expect(notes).toHaveLength(1);

  child.stdout.write(body);
  await tick();
  child.stdout.write("\r");
  await tick();
  child.stdout.write("x\n");
  expect(await ended).toBe(TEXT.messageTooLarge);
});

it("the_stderr_tail_counts_characters", async () => {
  const { conn, child } = start();
  child.stderr.write("😀".repeat(3_000));
  await tick();
  const tail = conn.stderrTail(2_000);
  expect([...tail]).toHaveLength(2_000);
  expect(tail).toBe("😀".repeat(2_000));
});

it("waiting_input_never_passes_its_cap", async () => {
  const { conn, child, ended } = start({ PATH: "/usr/bin" }, true);
  const big = { text: "y".repeat(1_000_000) };
  for (let i = 0; i < 40; i++) conn.notify("x/big", big);
  expect(await ended).toBe(TEXT.stoppedReading);
  expect(child.stdin.writableLength).toBeLessThanOrEqual(MAX_PENDING_WRITE_BYTES);
});

it.runIf(process.platform !== "win32")(
  "an_agent_that_exits_ends_its_group",
  async () => {
    const dir = mkdtempSync(join(tmpdir(), "peroun-acp-hostile-"));
    dirs.push(dir);
    const log = join(dir, "fake-agent.log");
    const path = join(dir, "scenario.json");
    writeFileSync(path, JSON.stringify({ child: true, exitOn: "initialize", log }));
    const env = { ...process.env };
    delete env.NODE_OPTIONS;
    const conn = openAgent(
      { program: process.execPath, args: [fakeAgent, path], name: "fake" },
      dir,
      env,
      FAST,
    );
    open.push(conn);
    const ended = new Promise<string>((done) => conn.onExit(done));
    const childPid = () => {
      try {
        const found = readFileSync(log, "utf8")
          .split("\n")
          .filter(Boolean)
          .map((l) => JSON.parse(l))
          .find((l) => typeof l.child === "number");
        return found?.child as number | undefined;
      } catch {
        return undefined;
      }
    };
    await waitFor(() => childPid() !== undefined);
    const pid = childPid() as number;
    try {
      await conn.request("initialize", INITIALIZE_PARAMS("0.9.0"), 10_000);
      expect(await ended).toBe(TEXT.exited(3));
      await conn.stop();
      await waitFor(() => !alive(pid), 3_000);
    } finally {
      if (alive(pid)) process.kill(pid, "SIGKILL");
    }
  },
  15_000,
);

it("prose_before_a_huge_token_survives_the_mask_bound", async () => {
  const prose = "The agent could not read the folder. ".repeat(10).slice(0, 400);
  const { conn, child } = start();
  const asked = conn.request("x/ask", {}, null).catch((e: unknown) => e);
  await tick();
  const message = `${prose} ${"a1".repeat(50_000)}`;
  child.stdout.write(line({ id: 1, error: { code: 1, message } }));
  const got = ((await asked) as RpcError).message;
  expect(got.startsWith(prose)).toBe(true);
  expect(got).toContain("…");
  expect(got).not.toContain("a1a1a1a1");
});

it("an_answer_that_cannot_be_sent_becomes_an_internal_error", async () => {
  const { conn, child } = start();
  const sent: string[] = [];
  const write = child.stdin.write.bind(child.stdin) as (c: unknown) => boolean;
  (child.stdin as unknown as { write: (c: unknown) => boolean }).write = (c) => {
    sent.push(String(c));
    return write(c);
  };
  conn.onRequest(async () => 10n);
  child.stdout.write(line({ id: 9, method: "x/ask", params: {} }));
  await waitFor(() => sent.length === 1);
  expect(JSON.parse(sent[0] as string)).toEqual({
    jsonrpc: "2.0",
    id: 9,
    error: { code: -32603, message: "Internal error" },
  });
});

it.runIf(process.platform !== "win32")(
  "an_exit_is_reported_once_its_group_is_gone",
  async () => {
    const dir = mkdtempSync(join(tmpdir(), "peroun-acp-hostile-"));
    dirs.push(dir);
    const log = join(dir, "fake-agent.log");
    const path = join(dir, "scenario.json");
    writeFileSync(path, JSON.stringify({ child: true, exitOn: "initialize", log }));
    const env = { ...process.env };
    delete env.NODE_OPTIONS;
    let childPid: number | undefined;
    const atExit: boolean[] = [];
    setProcessReporter((r: ProcessReport) => {
      if (!r.running && childPid !== undefined) atExit.push(alive(childPid));
    });
    const conn = openAgent(
      { program: process.execPath, args: [fakeAgent, path], name: "fake" },
      dir,
      env,
      { timeouts: { stopStep: 1_000 } },
    );
    open.push(conn);
    await waitFor(() => {
      try {
        const found = readFileSync(log, "utf8")
          .split("\n")
          .filter(Boolean)
          .map((l) => JSON.parse(l))
          .find((l) => typeof l.child === "number");
        childPid = found?.child;
      } catch {}
      return childPid !== undefined;
    });
    try {
      await conn.request("initialize", INITIALIZE_PARAMS("0.9.0"), 10_000).catch(() => {});
      await conn.stop();
      expect(atExit).toEqual([false]);
    } finally {
      if (childPid !== undefined && alive(childPid)) process.kill(childPid, "SIGKILL");
    }
  },
  15_000,
);

it("a_throwing_process_reporter_never_breaks_the_connection", async () => {
  const unhandled: unknown[] = [];
  const onUnhandled = (e: unknown) => unhandled.push(e);
  process.on("unhandledRejection", onUnhandled);
  try {
    setProcessReporter(() => {
      throw new Error("reporter failed");
    });
    const { conn, child, ended } = start();
    child.stdout.write(line(update("still read")));
    child.exit();
    expect(await ended).toBe(TEXT.exited(0));
    await expect(conn.stop()).resolves.toBeUndefined();
    await sleep(50);
    expect(unhandled).toEqual([]);
  } finally {
    process.off("unhandledRejection", onUnhandled);
  }
});
