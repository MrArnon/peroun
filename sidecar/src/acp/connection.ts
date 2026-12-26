import { type ChildProcess, spawn as nodeSpawn } from "node:child_process";
import type { AgentLaunch } from "../protocol.js";
import { agentEnv, clean, cut, maskSecrets } from "./limits.js";
import { acquireSlot, reportProcess } from "./processes.js";
import {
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
  clientCapabilities: { fs: { readTextFile: false, writeTextFile: false }, terminal: false },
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
      const whole = this.parts.length === 0 ? piece : Buffer.concat([...this.parts, piece], total);
      lines.push(whole.subarray(0, size));
      this.parts = [];
      this.kept = 0;
      from = nl + 1;
    }
    const rest = chunk.length - from;
    if (rest === 0) return lines;
    if (this.kept + rest > this.max) return this.overflow();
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

/** The last `n` UTF-16 units of `text`, never starting inside a surrogate pair. */
function lastChars(text: string, n: number): string {
  if (text.length <= n) return text;
  let at = text.length - n;
  const unit = text.charCodeAt(at);
  if (unit >= 0xdc00 && unit <= 0xdfff) at++;
  return text.slice(at);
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
  return new Connection(launch, cwd, env, deps, release);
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
        env: agentEnv(env),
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
      reportProcess({ pid: child.pid, startMs, running: true });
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
    this.release();
    if (this.pid !== null) reportProcess({ pid: this.pid, startMs: this.startMs, running: false });
    this.wakeExitWaiters();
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
    for (const cb of this.exitCbs.splice(0)) cb(reason);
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
    if (method === "session/update" && this.notificationCb) this.notificationCb(method, params);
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
    if (msg.error !== undefined && msg.error !== null) p.reject(this.agentError(msg.error));
    else p.resolve(msg.result);
  }

  private agentError(error: unknown): RpcError {
    const code = isObject(error) && Number.isInteger(error.code) ? (error.code as number) : -32603;
    const raw = isObject(error) && typeof error.message === "string" ? error.message : "";
    return new RpcError(code, cut(maskSecrets(clean(raw), this.env), MAX_RPC_ERROR_CHARS));
  }

  private answer(id: number | string, method: string, params: unknown): void {
    const cb = this.requestCb;
    const reply = (body: object) => this.write({ jsonrpc: "2.0", id, ...body });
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
    stdin.write(`${JSON.stringify(msg)}\n`);
    if (stdin.writableLength > MAX_PENDING_WRITE_BYTES) this.end(TEXT.stoppedReading);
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
    else queueMicrotask(() => cb(reason));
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
    if (!child || this.exited) return;
    const step = this.timeouts.stopStep;
    const stdin = child.stdin;
    if (stdin && !stdin.destroyed && !stdin.writableEnded) {
      // An input the agent stopped reading would never finish; drop what waits in it.
      if (this.reason === null) stdin.end();
      else stdin.destroy();
    }
    if (await this.exitWithin(step)) {
      // Programs the agent started may still run in its group.
      if (!this.windows) this.signalGroup("SIGTERM");
      return;
    }
    if (this.windows) this.taskkill();
    else this.signalGroup("SIGTERM");
    if (await this.exitWithin(step)) return;
    if (this.windows) return;
    this.signalGroup("SIGKILL");
    await this.exitWithin(step);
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
    const pid = this.pid;
    if (pid === null || pid <= 1) return;
    try {
      process.kill(-pid, signal);
    } catch {
      if (!this.exited) this.child?.kill(signal);
    }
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
