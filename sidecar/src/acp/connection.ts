import type { AgentLaunch } from "../protocol.js";
import { NOT_AVAILABLE, type Timeouts } from "./types.js";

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

/** Starts the agent program; throws `RpcError(-32000, TEXT.tooManyAgents)` without a free slot. */
export function openAgent(
  _launch: AgentLaunch,
  _cwd: string,
  _env: NodeJS.ProcessEnv,
  _deps?: ConnectionDeps,
): AgentConnection {
  throw new RpcError(BACKEND_ERROR, NOT_AVAILABLE);
}
