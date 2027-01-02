import { type ChildProcess, spawn as nodeSpawn } from "node:child_process";
import type { AgentLaunch } from "../protocol.js";
import { clean, cut, launchEnv, maskSecrets } from "./limits.js";
import { acquireSlot, reportProcess, trackAgent } from "./processes.js";
import {
  MASK,
  MAX_MALFORMED_LINES,
  MAX_MESSAGE_BYTES,
  MAX_PENDING_WRITE_BYTES,
  MAX_RPC_ERROR_CHARS,
  STDERR_RING_BYTES,
  TEXT,
  TIMEOUTS_MS,
  type Timeouts,
} from "./types.js";
import { systemRootOf, windowsCommand } from "./windows.js";

export type SpawnFn = typeof import("node:child_process").spawn;

export type ConnectionDeps = {
  spawn?: SpawnFn;
  platform?: NodeJS.Platform;
  systemRoot?: string;
  now?: () => number;
  /** Tests shorten limits; every other caller takes `TIMEOUTS_MS`. */
  timeouts?: Partial<Timeouts>;
};

/** What was dropped; never what it said. */
export type ConnectionCounts = {
  malformed: number;
  unknownIds: number;
  droppedNotifications: number;
};

export interface AgentConnection {
  readonly pid: number | null;
  readonly counts: ConnectionCounts;
  request(method: string, params: object, timeoutMs: number | null): Promise<unknown>;
  notify(method: string, params: object): void;
  onNotification(cb: (method: string, params: unknown) => void): void;
  /** `cb` rejects with an `RpcError`. */
  onRequest(cb: (method: string, params: unknown) => Promise<unknown>): void;
  onExit(cb: (reason: string) => void): void;
  stderrTail(maxChars: number): string;
  /** Ends the program after `session/close`, which the caller sends. */
  stop(): Promise<void>;
}

export class RpcError extends Error {
  constructor(
    readonly code: number,
    message: string,
    /** The agent answered with this error, rather than the connection failing. */
    readonly fromAgent = false,
  ) {
    super(message);
  }
}

const BACKEND_ERROR = -32000;
const METHOD_NOT_FOUND = { code: -32601, message: "Method not found" };
const INTERNAL_ERROR = { code: -32603, message: "Internal error" };
const PROTOCOL_VERSION = 1;

export const INITIALIZE_PARAMS = (version: string): object => ({
  protocolVersion: PROTOCOL_VERSION,
  clientCapabilities: {
    fs: { readTextFile: false, writeTextFile: false },
    terminal: false,
    auth: { terminal: true },
  },
  clientInfo: { name: "peroun", title: "Peroun", version },
});

/** The refusal for an `initialize` answer of another protocol version; `null` for version 1. */
export function checkVersion(result: unknown): string | null {
  const v = isObject(result) ? result.protocolVersion : undefined;
  if (v === PROTOCOL_VERSION) return null;
  return TEXT.version(typeof v === "number" ? String(v) : "unknown");
}

type Json = Record<string, unknown>;
const isObject = (v: unknown): v is Json =>
  typeof v === "object" && v !== null && !Array.isArray(v);

/** Splits bytes on `\n`, never keeping more than `max` bytes of a line that has not ended. */
class LineReader {
  private parts: Buffer[] = [];
  private kept = 0;

  constructor(private readonly max: number) {}

  /** The lines that ended in `chunk`, or `null` once a line passes `max`. */
  push(chunk: Buffer): Buffer[] | null {
    const lines: Buffer[] = [];
    let from = 0;
    for (;;) {
      const nl = chunk.indexOf(0x0a, from);
      if (nl < 0) break;
      const piece = chunk.subarray(from, nl);
      const total = this.kept + piece.length;
      const last = piece.length > 0 ? piece[piece.length - 1] : this.parts.at(-1)?.at(-1);
      const size = last === 0x0d ? total - 1 : total;
      if (size > this.max) return this.overflow();
      lines.push(
        this.parts.length === 0
          ? piece.subarray(0, size)
          : Buffer.concat([...this.parts, piece], size),
      );
      this.parts = [];
      this.kept = 0;
      from = nl + 1;
    }
    const rest = chunk.length - from;
    if (rest === 0) return lines;
    // One `\r` past `max` may still be dropped before the `\n`.
    const over = this.kept + rest - this.max;
    if (over > 1 || (over === 1 && chunk[chunk.length - 1] !== 0x0d)) return this.overflow();
    this.parts.push(from === 0 ? chunk : chunk.subarray(from));
    this.kept += rest;
    return lines;
  }

  private overflow(): null {
    this.parts = [];
    this.kept = 0;
    return null;
  }
}

/** The last `size` bytes written. */
class Ring {
  private buf: Buffer | null = null;
  private start = 0;
  private len = 0;

  constructor(private readonly size: number) {}

  write(chunk: Buffer): void {
    const size = this.size;
    this.buf ??= Buffer.alloc(size);
    if (chunk.length >= size) {
      chunk.copy(this.buf, 0, chunk.length - size);
      this.start = 0;
      this.len = size;
      return;
    }
    const at = (this.start + this.len) % size;
    const first = Math.min(chunk.length, size - at);
    chunk.copy(this.buf, at, 0, first);
    chunk.copy(this.buf, 0, first);
    this.len += chunk.length;
    if (this.len > size) {
      this.start = (this.start + this.len - size) % size;
      this.len = size;
    }
  }

  bytes(): Buffer {
    const out = Buffer.alloc(this.len);
    if (!this.buf) return out;
    const first = Math.min(this.len, this.size - this.start);
    this.buf.copy(out, 0, this.start, this.start + first);
    this.buf.copy(out, first, 0, this.len - first);
    return out;
  }
}

type Pending = {
  resolve: (v: unknown) => void;
  reject: (e: Error) => void;
  timer: NodeJS.Timeout | undefined;
};

const codeOf = (e: unknown) => {
  const code = isObject(e) ? e.code : undefined;
  return typeof code === "string" ? cut(clean(code), 64) : "unknown";
};

const isHigh = (unit: number) => unit >= 0xd800 && unit <= 0xdbff;
const isLow = (unit: number) => unit >= 0xdc00 && unit <= 0xdfff;

/** The last `n` characters (code points) of `text`. */
function lastChars(text: string, n: number): string {
  let at = text.length;
  for (let left = n; left > 0 && at > 0; left--) {
    at -= at >= 2 && isLow(text.charCodeAt(at - 1)) && isHigh(text.charCodeAt(at - 2)) ? 2 : 1;
  }
  return text.slice(at);
}

/** Room past a cut for a token shape that starts before it. */
const TOKEN_MARGIN_CHARS = 4_096;

/**
 * `raw` cleaned, masked and cut to `maxChars`. Only a bounded head is masked, because the token
 * patterns overflow the regexp stack on megabytes. A secret the bound cuts in half masks
 * differently in a head shorter by `margin`, so only the text both heads agree on is kept.
 */
function maskedHead(raw: string, env: NodeJS.ProcessEnv, maxChars: number): string {
  let longest = 0;
  for (const v of Object.values(env))
    if (typeof v === "string") longest = Math.max(longest, v.length);
  const margin = longest + TOKEN_MARGIN_CHARS;
  const bound = maxChars + 2 * margin;
  if (raw.length <= bound) return cut(maskSecrets(clean(raw), env), maxChars);
  const short = maskSecrets(clean(raw.slice(0, bound - margin)), env);
  const long = maskSecrets(clean(raw.slice(0, bound)), env);
  let end = 0;
  while (end < short.length && short.charCodeAt(end) === long.charCodeAt(end)) end++;
  if (end > 0 && isHigh(long.charCodeAt(end - 1))) end--;
  const kept = long.slice(0, end);
  return cut(kept.endsWith(MASK) ? kept : kept + MASK, maxChars);
}

/** Runs `cb`; a throw in a caller's handler must never leave the stream handler. */
function guarded(cb: () => void): void {
  try {
    cb();
  } catch {}
}

/** Starts the agent program; throws `RpcError(-32000, TEXT.tooManyAgents)` without a free slot. */
export function openAgent(
  launch: AgentLaunch,
  cwd: string,
  env: NodeJS.ProcessEnv,
  deps: ConnectionDeps = {},
): AgentConnection {
  const release = acquireSlot();
  if (!release) throw new RpcError(BACKEND_ERROR, TEXT.tooManyAgents);
  let released = false;
  let untrack: (() => void) | null = null;
  const conn = new Connection(launch, cwd, env, deps, () => {
    released = true;
    untrack?.();
    release();
  });
  if (!released) untrack = trackAgent(conn);
  return conn;
}

class Connection implements AgentConnection {
  pid: number | null = null;
  readonly counts: ConnectionCounts = { malformed: 0, unknownIds: 0, droppedNotifications: 0 };
  private readonly spawn: SpawnFn;
  private readonly windows: boolean;
  private readonly systemRoot: string;
  private readonly timeouts: Timeouts;
  private readonly reader = new LineReader(MAX_MESSAGE_BYTES);
  private readonly ring = new Ring(STDERR_RING_BYTES);
  private readonly decoder = new TextDecoder("utf-8", { fatal: true });
  private readonly pending = new Map<number, Pending>();
  private readonly exitCbs: ((reason: string) => void)[] = [];
  private readonly exitWaiters: (() => void)[] = [];
  private child: ChildProcess | null = null;
  private nextId = 1;
  private startMs = 0;
  private exited = false;
  private reason: string | null = null;
  private stopping: Promise<void> | null = null;
  private groupEnded: Promise<void> = Promise.resolve();
  private notificationCb: ((method: string, params: unknown) => void) | null = null;
  private requestCb: ((method: string, params: unknown) => Promise<unknown>) | null = null;

  constructor(
    launch: AgentLaunch,
    cwd: string,
    private readonly env: NodeJS.ProcessEnv,
    deps: ConnectionDeps,
    private readonly release: () => void,
  ) {
    this.spawn = deps.spawn ?? nodeSpawn;
    this.windows = (deps.platform ?? process.platform) === "win32";
    this.systemRoot = deps.systemRoot ?? systemRootOf(env);
    this.timeouts = { ...TIMEOUTS_MS, ...deps.timeouts };
    let file = launch.program;
    let args = launch.args;
    let verbatim = false;
    if (this.windows) {
      const command = windowsCommand(file, args, this.systemRoot);
      if ("refused" in command) {
        this.notStarted(command.refused);
        return;
      }
      ({ file, args, verbatim } = command);
    }
    try {
      this.child = this.spawn(file, args, {
        shell: false,
        cwd,
        env: launchEnv(env, launch, this.windows),
        stdio: ["pipe", "pipe", "pipe"],
        windowsHide: true,
        ...(this.windows ? { windowsVerbatimArguments: verbatim } : { detached: true }),
      });
    } catch (e) {
      this.notStarted(TEXT.couldNotStart(codeOf(e)));
      return;
    }
    this.attach(this.child, (deps.now ?? Date.now)());
  }

  private attach(child: ChildProcess, startMs: number): void {
    if (typeof child.pid === "number") {
      this.pid = child.pid;
      this.startMs = startMs;
      const pid = child.pid;
      guarded(() => reportProcess({ pid, startMs, running: true }));
    }
    child.on("error", (e) => {
      if (this.pid === null) this.notStarted(TEXT.couldNotStart(codeOf(e)));
    });
    child.on("exit", (code, signal) => {
      const reason = signal ? TEXT.signalled(signal) : TEXT.exited(code ?? 0);
      this.onChildExit();
      // Output written just before the exit may still be in the pipe; `close` waits for it.
      setTimeout(() => this.end(reason), this.timeouts.stopStep);
    });
    child.on("close", (code, signal) => {
      this.onChildExit();
      this.end(signal ? TEXT.signalled(signal) : TEXT.exited(code ?? 0));
    });
    child.stdout?.on("data", (chunk: Buffer) => this.read(chunk));
    child.stderr?.on("data", (chunk: Buffer) => this.ring.write(chunk));
    child.stdout?.on("error", () => {});
    child.stderr?.on("error", () => {});
    child.stdin?.on("error", () => this.end(TEXT.closedInput));
  }

  private notStarted(reason: string): void {
    this.exited = true;
    this.release();
    this.wakeExitWaiters();
    this.end(reason);
  }

  private onChildExit(): void {
    if (this.exited) return;
    this.exited = true;
    const pid = this.pid;
    const gone = () => {
      this.release();
      const startMs = this.startMs;
      if (pid !== null) guarded(() => reportProcess({ pid, startMs, running: false }));
    };
    // Programs the agent started may still run in its group; while one does, its id is not reused.
    // The exit is reported once they are gone, so the core still ends the group if the sidecar dies.
    if (this.windows) gone();
    else this.groupEnded = this.endGroup().then(gone, gone);
    this.wakeExitWaiters();
  }

  private async endGroup(): Promise<void> {
    if (!this.groupSignal("SIGTERM")) return;
    const until = Date.now() + this.timeouts.stopStep;
    while (Date.now() < until) {
      await new Promise((done) => setTimeout(done, 20));
      if (!this.groupSignal(0)) return;
    }
    this.groupSignal("SIGKILL");
  }

  /** Whether the group still had a member to signal. */
  private groupSignal(signal: NodeJS.Signals | 0): boolean {
    const pid = this.pid;
    if (pid === null || pid <= 1) return false;
    try {
      process.kill(-pid, signal);
      return true;
    } catch {
      return false;
    }
  }

  private wakeExitWaiters(): void {
    for (const wake of this.exitWaiters.splice(0)) wake();
  }

  private end(reason: string): void {
    if (this.reason !== null) return;
    this.reason = reason;
    for (const p of this.pending.values()) {
      clearTimeout(p.timer);
      p.reject(new RpcError(BACKEND_ERROR, reason));
    }
    this.pending.clear();
    for (const cb of this.exitCbs.splice(0)) guarded(() => cb(reason));
    if (!this.exited) void this.stop();
  }

  private read(chunk: Buffer): void {
    if (this.reason !== null) return;
    const lines = this.reader.push(chunk);
    if (lines === null) {
      this.end(TEXT.messageTooLarge);
      return;
    }
    for (const line of lines) {
      if (this.reason !== null) return;
      if (line.length > 0) this.handleLine(line);
    }
  }

  private handleLine(line: Buffer): void {
    let msg: unknown;
    try {
      msg = JSON.parse(this.decoder.decode(line));
    } catch {
      this.malformedLine();
      return;
    }
    if (!isObject(msg) || msg.jsonrpc !== "2.0") {
      this.malformedLine();
      return;
    }
    try {
      this.dispatch(msg);
    } catch {
      this.malformedLine();
    }
  }

  private dispatch(msg: Json): void {
    const { id, method } = msg;
    if (typeof method === "string") {
      if (id === undefined) this.notification(method, msg.params);
      else if (typeof id === "number" || typeof id === "string")
        this.answer(id, method, msg.params);
      else this.malformedLine();
    } else if ("id" in msg && ("result" in msg || "error" in msg)) {
      this.settle(msg);
    } else {
      this.malformedLine();
    }
  }

  private malformedLine(): void {
    this.counts.malformed++;
    if (this.counts.malformed >= MAX_MALFORMED_LINES) this.end(TEXT.malformed);
  }

  private notification(method: string, params: unknown): void {
    const cb = this.notificationCb;
    if (method === "session/update" && cb) guarded(() => cb(method, params));
    else this.counts.droppedNotifications++;
  }

  private settle(msg: Json): void {
    const p = typeof msg.id === "number" ? this.pending.get(msg.id) : undefined;
    if (!p || typeof msg.id !== "number") {
      this.counts.unknownIds++;
      return;
    }
    this.pending.delete(msg.id);
    clearTimeout(p.timer);
    if (msg.error === undefined || msg.error === null) {
      p.resolve(msg.result);
      return;
    }
    const error = msg.error;
    const code = isObject(error) && Number.isInteger(error.code) ? (error.code as number) : -32603;
    let message = "";
    try {
      const raw = isObject(error) && typeof error.message === "string" ? error.message : "";
      message = maskedHead(raw, this.env, MAX_RPC_ERROR_CHARS);
    } finally {
      p.reject(new RpcError(code, message, true));
    }
  }

  private answer(id: number | string, method: string, params: unknown): void {
    const cb = this.requestCb;
    // A handler's result that cannot be serialised must not become an unhandled rejection.
    const reply = (body: object) => {
      try {
        this.write({ jsonrpc: "2.0", id, ...body });
      } catch {
        guarded(() => this.write({ jsonrpc: "2.0", id, error: INTERNAL_ERROR }));
      }
    };
    if (!cb) {
      reply({ error: METHOD_NOT_FOUND });
      return;
    }
    Promise.resolve()
      .then(() => cb(method, params))
      .then(
        (result) => reply({ result: result ?? null }),
        (e: unknown) =>
          reply({
            error: e instanceof RpcError ? { code: e.code, message: e.message } : INTERNAL_ERROR,
          }),
      );
  }

  private write(msg: object): void {
    const stdin = this.child?.stdin;
    if (this.reason !== null || !stdin || stdin.destroyed || stdin.writableEnded) return;
    const line = `${JSON.stringify(msg)}\n`;
    if (stdin.writableLength + Buffer.byteLength(line) > MAX_PENDING_WRITE_BYTES) {
      this.end(TEXT.stoppedReading);
      return;
    }
    stdin.write(line);
  }

  request(method: string, params: object, timeoutMs: number | null): Promise<unknown> {
    if (this.reason !== null) return Promise.reject(new RpcError(BACKEND_ERROR, this.reason));
    const id = this.nextId++;
    return new Promise((resolve, reject) => {
      const timer =
        timeoutMs === null
          ? undefined
          : setTimeout(() => {
              this.pending.delete(id);
              reject(new RpcError(BACKEND_ERROR, TEXT.notInTime(method)));
            }, timeoutMs);
      this.pending.set(id, { resolve, reject, timer });
      this.write({ jsonrpc: "2.0", id, method, params });
    });
  }

  notify(method: string, params: object): void {
    this.write({ jsonrpc: "2.0", method, params });
  }

  onNotification(cb: (method: string, params: unknown) => void): void {
    this.notificationCb = cb;
  }

  onRequest(cb: (method: string, params: unknown) => Promise<unknown>): void {
    this.requestCb = cb;
  }

  onExit(cb: (reason: string) => void): void {
    const reason = this.reason;
    if (reason === null) this.exitCbs.push(cb);
    else queueMicrotask(() => guarded(() => cb(reason)));
  }

  stderrTail(maxChars: number): string {
    const text = new TextDecoder("utf-8").decode(this.ring.bytes());
    return lastChars(maskSecrets(clean(text), this.env), maxChars);
  }

  stop(): Promise<void> {
    this.stopping ??= this.runStop();
    return this.stopping;
  }

  private async runStop(): Promise<void> {
    const child = this.child;
    if (!child || this.exited) return this.groupEnded;
    const step = this.timeouts.stopStep;
    const stdin = child.stdin;
    if (stdin && !stdin.destroyed && !stdin.writableEnded) {
      // An input the agent stopped reading would never finish; drop what waits in it.
      if (this.reason === null) stdin.end();
      else stdin.destroy();
    }
    if (await this.exitWithin(step)) return this.groupEnded;
    if (this.windows) this.taskkill();
    else this.signalGroup("SIGTERM");
    if (await this.exitWithin(step)) return this.groupEnded;
    if (this.windows) return;
    this.signalGroup("SIGKILL");
    if (await this.exitWithin(step)) return this.groupEnded;
  }

  private exitWithin(ms: number): Promise<boolean> {
    if (this.exited) return Promise.resolve(true);
    return new Promise((done) => {
      const timer = setTimeout(() => done(false), ms);
      this.exitWaiters.push(() => {
        clearTimeout(timer);
        done(true);
      });
    });
  }

  private signalGroup(signal: NodeJS.Signals): void {
    if (this.pid === null || this.pid <= 1) return;
    if (!this.groupSignal(signal) && !this.exited) this.child?.kill(signal);
  }

  private taskkill(): void {
    const pid = this.pid;
    if (pid === null) return;
    const kill = () => this.child?.kill();
    try {
      const tk = this.spawn(
        `${this.systemRoot}\\System32\\taskkill.exe`,
        ["/PID", String(pid), "/T", "/F"],
        {
          shell: false,
          stdio: "ignore",
          windowsHide: true,
        },
      );
      tk.on("error", kill);
    } catch {
      kill();
    }
  }
}
