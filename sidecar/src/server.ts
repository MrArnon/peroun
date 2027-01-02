import * as account from "./acp/account.js";
import { RpcError } from "./acp/connection.js";
import {
  MAX_AUTH_METHOD_ID_CHARS,
  MAX_LAUNCH_ARG_CHARS,
  MAX_LAUNCH_ARGS,
  MAX_LAUNCH_NAME_CHARS,
  MAX_OPTION_ID_CHARS,
  MAX_OPTION_VALUE_CHARS,
  MAX_PATH_CHARS,
} from "./acp/types.js";
import type { AgentBackend, AgentSession, AgentTools, OptionAnswer } from "./backend.js";
import { FORK_FAILED, FORK_NOT_SAVED, FORK_NOT_STARTED } from "./claude/checkpoints.js";
import { isMessageId, parseImages } from "./claude/content.js";
import { MAX_LIVE_ROWS, SESSION_CLOSED } from "./claude/mcp.js";
import { isTaskId } from "./claude/tasks.js";
import {
  type AgentEvent,
  type AgentLaunch,
  type AgentResponse,
  type ConfigProvenance,
  encode,
  isEffortLevel,
  isPermissionMode,
  type PermissionMode,
  type ProcessReport,
  type PromptImage,
  type StartParams,
} from "./protocol.js";

const METHOD_NOT_FOUND = -32601;
const INVALID_PARAMS = -32602;
const BACKEND_ERROR = -32000;
const INVALID_REQUEST = -32600;

const isObject = (v: unknown): v is Record<string, unknown> =>
  typeof v === "object" && v !== null && !Array.isArray(v);

const isString = (v: unknown): v is string => typeof v === "string";

function objectParams(params: unknown): Record<string, unknown> {
  if (!isObject(params)) throw new RpcError(INVALID_PARAMS, "params must be an object");
  return params;
}

function requireString(p: Record<string, unknown>, key: string): string {
  const v = p[key];
  if (!isString(v)) throw new RpcError(INVALID_PARAMS, `${key} must be a string`);
  return v;
}

const chars = (v: string) => [...v].length;

/** A string of `min` to `max` characters (code points). */
function boundedString(v: unknown, min: number, max: number, what: string): string {
  if (!isString(v) || chars(v) < min || chars(v) > max) {
    throw new RpcError(INVALID_PARAMS, `${what} must be ${min} to ${max} characters`);
  }
  return v;
}

const LINE_BREAK_OR_NUL = /[\0\r\n]/;
// As the core's profile ids.
const CONNECTION_ID_CHARS = 64;
const CONNECTION_ID = /^[A-Za-z0-9_-]+$/;

// A local path only: a drive path on Windows, else "/" but not "//"; never a network path.
const LOCAL_PATH = process.platform === "win32" ? /^[A-Za-z]:[\\/]/ : /^\/(?!\/)/;

function absolutePath(v: unknown, what: string): string {
  if (
    !isString(v) ||
    !LOCAL_PATH.test(v) ||
    chars(v) > MAX_PATH_CHARS ||
    LINE_BREAK_OR_NUL.test(v)
  ) {
    throw new RpcError(INVALID_PARAMS, `${what} must be an absolute path`);
  }
  return v;
}

function parseLaunch(v: unknown): AgentLaunch {
  if (!isObject(v)) throw new RpcError(INVALID_PARAMS, "agent must be an object");
  const program = absolutePath(v.program, "agent.program");
  const args = v.args;
  const argOk = (a: unknown) =>
    isString(a) && chars(a) <= MAX_LAUNCH_ARG_CHARS && !LINE_BREAK_OR_NUL.test(a);
  if (!Array.isArray(args) || args.length > MAX_LAUNCH_ARGS || !args.every(argOk)) {
    throw new RpcError(INVALID_PARAMS, "agent.args are not valid");
  }
  const name = boundedString(v.name, 1, MAX_LAUNCH_NAME_CHARS, "agent.name");
  const out: AgentLaunch = { program, args: args as string[], name };
  if (v.env !== undefined) out.env = parseLaunchEnv(v.env);
  const unset = v.unset === undefined ? undefined : parseNames(v.unset, "agent.unset");
  const prefixes =
    v.unsetPrefixes === undefined ? undefined : parseNames(v.unsetPrefixes, "agent.unsetPrefixes");
  if ((unset?.length ?? 0) + (prefixes?.length ?? 0) > MAX_LAUNCH_UNSET) {
    throw new RpcError(INVALID_PARAMS, "agent.unset is too long");
  }
  if (unset !== undefined) out.unset = unset;
  if (prefixes !== undefined) out.unsetPrefixes = prefixes;
  if (v.connection !== undefined)
    out.connection = parseConnection(v.connection, "agent.connection");
  return out;
}

const MAX_LAUNCH_ENV = 64;
const MAX_LAUNCH_UNSET = 256;
const MAX_ENV_NAME_CHARS = 256;
const MAX_ENV_VALUE_BYTES = 32 * 1024;
const ENV_NAME = /^[A-Za-z_][A-Za-z0-9_]*$/;

const envName = (n: unknown): n is string =>
  isString(n) && n.length <= MAX_ENV_NAME_CHARS && ENV_NAME.test(n);

function parseLaunchEnv(v: unknown): Record<string, string> {
  if (!isObject(v) || Array.isArray(v))
    throw new RpcError(INVALID_PARAMS, "agent.env is not valid");
  const entries = Object.entries(v);
  const valueOk = (x: unknown) =>
    isString(x) &&
    Buffer.byteLength(x, "utf8") <= MAX_ENV_VALUE_BYTES &&
    !LINE_BREAK_OR_NUL.test(x);
  if (entries.length > MAX_LAUNCH_ENV || !entries.every(([k, x]) => envName(k) && valueOk(x))) {
    throw new RpcError(INVALID_PARAMS, "agent.env is not valid");
  }
  return Object.fromEntries(entries) as Record<string, string>;
}

function parseNames(v: unknown, what: string): string[] {
  if (!Array.isArray(v) || v.length > MAX_LAUNCH_UNSET || !v.every(envName)) {
    throw new RpcError(INVALID_PARAMS, `${what} is not valid`);
  }
  return v as string[];
}

function parseConnection(v: unknown, what: string): string {
  const id = boundedString(v, 1, CONNECTION_ID_CHARS, what);
  if (!CONNECTION_ID.test(id)) throw new RpcError(INVALID_PARAMS, `${what} is not valid`);
  return id;
}

function parseStart(params: unknown): StartParams {
  const p = objectParams(params);
  const out = {
    sessionKey: requireString(p, "sessionKey"),
    cwd: requireString(p, "cwd"),
  } as StartParams;
  if (p.agent !== undefined) out.agent = parseLaunch(p.agent);
  if (out.agent === undefined || p.claudePath !== undefined) {
    out.claudePath = requireString(p, "claudePath");
  }
  if (p.resumeId !== undefined) out.resumeId = requireString(p, "resumeId");
  if (p.permissionMode !== undefined) out.permissionMode = parseMode(p.permissionMode);
  if (isObject(p.settings)) out.settings = p.settings;
  if (p.stripAuthEnv !== undefined) {
    if (typeof p.stripAuthEnv !== "boolean") {
      throw new RpcError(INVALID_PARAMS, "stripAuthEnv must be a boolean");
    }
    out.stripAuthEnv = p.stripAuthEnv;
  }
  if (p.keepEnv !== undefined) {
    if (!Array.isArray(p.keepEnv) || !p.keepEnv.every(isString)) {
      throw new RpcError(INVALID_PARAMS, "keepEnv must be a list of strings");
    }
    out.keepEnv = p.keepEnv;
  }
  if (isObject(p.env)) out.env = p.env as Record<string, string>;
  if (p.configDir !== undefined) out.configDir = absolutePath(p.configDir, "configDir");
  if (p.connection !== undefined) out.connection = parseConnection(p.connection, "connection");
  return out;
}

const queuedOf = (answer: OptionAnswer): { queued: boolean } => ({
  queued: answer?.queued === true,
});

function parseMode(v: unknown): PermissionMode {
  if (!isPermissionMode(v)) throw new RpcError(INVALID_PARAMS, "unknown permission mode");
  return v;
}

function parsePromptExtra(
  p: Record<string, unknown>,
): { uuid?: string; images?: PromptImage[] } | undefined {
  const extra: { uuid?: string; images?: PromptImage[] } = {};
  if (p.uuid !== undefined) {
    if (!isMessageId(p.uuid)) throw new RpcError(INVALID_PARAMS, "uuid is not a message id");
    extra.uuid = p.uuid;
  }
  if (p.images !== undefined) {
    try {
      extra.images = parseImages(p.images);
    } catch {
      throw new RpcError(INVALID_PARAMS, "images are not valid");
    }
  }
  return extra.uuid === undefined && extra.images === undefined ? undefined : extra;
}

const RELOAD_BUSY = "The session is busy; try again when it is idle.";
const MAX_SERVER_NAME = 200;

function parseServerName(v: unknown): string {
  const length = typeof v === "string" ? [...v].length : 0;
  if (!isString(v) || length < 1 || length > MAX_SERVER_NAME || /\p{Cc}/u.test(v)) {
    throw new RpcError(INVALID_PARAMS, "name is not a server name");
  }
  return v;
}

const isClosed = (e: unknown): boolean => e instanceof Error && e.message === SESSION_CLOSED;

// SDK error text can echo addresses and tokens, so it never reaches the reply.
async function plain<T>(work: Promise<T>, message: string): Promise<T> {
  try {
    return await work;
  } catch (e) {
    throw new RpcError(BACKEND_ERROR, isClosed(e) ? SESSION_CLOSED : message);
  }
}

function parseMessageId(p: Record<string, unknown>): string {
  if (!isMessageId(p.uuid)) throw new RpcError(INVALID_PARAMS, "uuid is not a message id");
  return p.uuid;
}

const FORK_MESSAGES = [FORK_NOT_STARTED, FORK_NOT_SAVED, FORK_FAILED];

const optionalString = (v: unknown): boolean => v === undefined || typeof v === "string";

function parseResponse(v: unknown): AgentResponse {
  const bad = () => new RpcError(INVALID_PARAMS, "response is not a valid agent response");
  if (!isObject(v)) throw bad();
  if (v.kind === "permission") {
    const decisions = ["allowOnce", "allowAlways", "deny"];
    if (!decisions.includes(v.decision as string) || !optionalString(v.message)) throw bad();
  } else if (v.kind === "question") {
    const a = v.answers;
    if (!isObject(a) || !Object.values(a).every((x) => typeof x === "string")) throw bad();
  } else if (v.kind === "plan") {
    if (typeof v.approve !== "boolean" || !optionalString(v.feedback)) throw bad();
  } else {
    throw bad();
  }
  return v as AgentResponse;
}

export type ServerExtra = {
  acp?: AgentBackend;
  tools?: AgentTools;
  /** Asks the agent's own settings merge which source each setting comes from. */
  config?: { resolve(cwd: string): Promise<ConfigProvenance> };
  /** Stops agent programs no session holds yet, such as listings, checks and starts. */
  stopAgents?: () => Promise<void>;
};

export type Server = {
  handle(line: string): Promise<void>;
  closeAll(): Promise<void>;
  processReport(r: ProcessReport): void;
};

function parseToolParams(params: unknown): { agent: AgentLaunch; cwd: string } {
  const p = objectParams(params);
  return { agent: parseLaunch(p.agent), cwd: absolutePath(p.cwd, "cwd") };
}

function parseConfigValue(v: unknown): string | boolean {
  if (typeof v === "boolean") return v;
  return boundedString(v, 0, MAX_OPTION_VALUE_CHARS, "value");
}

export function createServer(
  backend: AgentBackend,
  write: (line: string) => void,
  extra: ServerExtra = {},
): Server {
  type Entry = { session?: AgentSession; open: boolean };
  const sessions = new Map<string, Entry>();

  // A broken output pipe must not turn into an unhandled rejection.
  const safeWrite = (line: string) => {
    try {
      write(line);
    } catch {
      console.error("sidecar: write failed");
    }
  };

  const notify = (sessionKey: string, event: AgentEvent) =>
    safeWrite(encode({ jsonrpc: "2.0", method: "session/event", params: { sessionKey, event } }));

  async function closeSession(
    key: string,
    entry: Entry,
    reason: string,
    opts?: { quitting: true },
  ): Promise<void> {
    entry.open = false;
    sessions.delete(key);
    try {
      await (opts ? entry.session?.close(opts) : entry.session?.close());
    } finally {
      notify(key, { kind: "closed", reason });
    }
  }

  const session = (p: Record<string, unknown>): AgentSession => {
    const found = sessions.get(requireString(p, "sessionKey"));
    if (!found?.session) throw new RpcError(INVALID_PARAMS, "unknown sessionKey");
    return found.session;
  };

  async function dispatch(method: string, params: unknown): Promise<unknown> {
    switch (method) {
      case "initialize":
        return { protocolVersion: 1, backends: extra.acp ? ["claude", "acp"] : ["claude"] };
      case "session/start": {
        const p = parseStart(params);
        const chosen = p.agent ? extra.acp : backend;
        if (!chosen) throw new RpcError(INVALID_PARAMS, "this sidecar cannot start other agents");
        if (sessions.has(p.sessionKey)) throw new RpcError(INVALID_PARAMS, "sessionKey in use");
        const entry: Entry = { open: true };
        sessions.set(p.sessionKey, entry);
        try {
          entry.session = await chosen.start(p, (e) => {
            if (entry.open) notify(p.sessionKey, e);
          });
          // The sidecar began quitting while this session started.
          if (!entry.open) await entry.session.close({ quitting: true }).catch(() => {});
        } catch (e) {
          entry.open = false;
          sessions.delete(p.sessionKey);
          throw e;
        }
        return { sessionKey: p.sessionKey };
      }
      case "session/prompt": {
        const p = objectParams(params);
        const s = session(p);
        const text = requireString(p, "text");
        await s.prompt(text, parsePromptExtra(p));
        return {};
      }
      case "session/interrupt": {
        await session(objectParams(params)).interrupt();
        return {};
      }
      case "session/setMode": {
        const p = objectParams(params);
        const s = session(p);
        return queuedOf(await s.setMode(parseMode(p.mode)));
      }
      case "session/setModel": {
        const p = objectParams(params);
        const s = session(p);
        const model = requireString(p, "model");
        if (!/^[^\s\p{Cc}]{1,200}$/u.test(model)) {
          throw new RpcError(INVALID_PARAMS, "model is not a model id");
        }
        if (!s.setModel) throw new RpcError(METHOD_NOT_FOUND, "this backend cannot change models");
        return queuedOf(await s.setModel(model));
      }
      case "session/setEffort": {
        const p = objectParams(params);
        const s = session(p);
        const level = p.level;
        if (!isEffortLevel(level)) throw new RpcError(INVALID_PARAMS, "unknown effort level");
        if (!s.setEffort) throw new RpcError(METHOD_NOT_FOUND, "this backend cannot set effort");
        return queuedOf(await s.setEffort(level));
      }
      case "session/respond": {
        const p = objectParams(params);
        const s = session(p);
        s.respond(requireString(p, "requestId"), parseResponse(p.response));
        return {};
      }
      case "session/mcpStatus": {
        const s = session(objectParams(params));
        if (!s.mcpStatus)
          throw new RpcError(METHOD_NOT_FOUND, "this agent cannot report MCP status");
        const servers = await plain(s.mcpStatus(), "Could not read the server status");
        return { servers: servers.slice(0, MAX_LIVE_ROWS) };
      }
      case "session/mcpReconnect": {
        const p = objectParams(params);
        const s = session(p);
        const name = parseServerName(p.name);
        if (!s.mcpReconnect) {
          throw new RpcError(METHOD_NOT_FOUND, "this agent cannot reconnect servers");
        }
        await plain(s.mcpReconnect(name), "Could not reconnect the server");
        return {};
      }
      case "session/mcpToggle": {
        const p = objectParams(params);
        const s = session(p);
        const name = parseServerName(p.name);
        if (typeof p.enabled !== "boolean") {
          throw new RpcError(INVALID_PARAMS, "enabled must be a boolean");
        }
        if (!s.mcpToggle)
          throw new RpcError(METHOD_NOT_FOUND, "this agent cannot turn servers off");
        await plain(s.mcpToggle(name, p.enabled), "Could not change the server");
        return {};
      }
      case "session/reloadPlugins": {
        const p = objectParams(params);
        const s = session(p);
        if (p.force !== undefined && typeof p.force !== "boolean") {
          throw new RpcError(INVALID_PARAMS, "force must be a boolean");
        }
        if (!s.reloadPlugins)
          throw new RpcError(METHOD_NOT_FOUND, "this agent cannot reload plugins");
        try {
          return await s.reloadPlugins(p.force === true);
        } catch (e) {
          if (isClosed(e)) throw new RpcError(BACKEND_ERROR, SESSION_CLOSED);
          const busy =
            (e as { errorCode?: unknown } | null)?.errorCode === "reload_plugins_busy" ||
            (e instanceof Error && /busy/i.test(e.message));
          throw new RpcError(BACKEND_ERROR, busy ? RELOAD_BUSY : "Could not reload plugins");
        }
      }
      case "session/rewindFiles": {
        const p = objectParams(params);
        const s = session(p);
        const uuid = parseMessageId(p);
        if (typeof p.dryRun !== "boolean") {
          throw new RpcError(INVALID_PARAMS, "dryRun must be a boolean");
        }
        if (!s.rewindFiles) throw new RpcError(METHOD_NOT_FOUND, "this agent cannot rewind files");
        return await plain(s.rewindFiles(uuid, p.dryRun), "Could not rewind files");
      }
      case "session/fork": {
        const p = objectParams(params);
        const s = session(p);
        const uuid = parseMessageId(p);
        if (!s.fork) throw new RpcError(METHOD_NOT_FOUND, "this agent cannot fork sessions");
        try {
          return await s.fork(uuid);
        } catch (e) {
          const known = e instanceof Error && FORK_MESSAGES.includes(e.message);
          throw new RpcError(BACKEND_ERROR, known ? (e as Error).message : FORK_FAILED);
        }
      }
      case "session/stopTask": {
        const p = objectParams(params);
        const s = session(p);
        if (!isTaskId(p.taskId)) throw new RpcError(INVALID_PARAMS, "taskId is not a task id");
        if (!s.stopTask) throw new RpcError(METHOD_NOT_FOUND, "this agent cannot stop tasks");
        await plain(s.stopTask(p.taskId), "Could not stop the task");
        return {};
      }
      case "session/backgroundTasks": {
        const p = objectParams(params);
        const s = session(p);
        if (!isTaskId(p.toolUseId)) {
          throw new RpcError(INVALID_PARAMS, "toolUseId is not a tool use id");
        }
        if (!s.backgroundTasks) {
          throw new RpcError(METHOD_NOT_FOUND, "this agent cannot move work to the background");
        }
        const moved = await plain(
          s.backgroundTasks(p.toolUseId),
          "Could not move the work to the background",
        );
        return { moved };
      }
      case "session/setAgentMode": {
        const p = objectParams(params);
        const s = session(p);
        const modeId = boundedString(p.modeId, 1, MAX_OPTION_VALUE_CHARS, "modeId");
        if (!s.setAgentMode) throw new RpcError(METHOD_NOT_FOUND, "this agent has no modes");
        await s.setAgentMode(modeId);
        return {};
      }
      case "session/setConfig": {
        const p = objectParams(params);
        const s = session(p);
        const configId = boundedString(p.configId, 1, MAX_OPTION_ID_CHARS, "configId");
        const value = parseConfigValue(p.value);
        if (!s.setConfig) throw new RpcError(METHOD_NOT_FOUND, "this agent has no options");
        await s.setConfig(configId, value);
        return {};
      }
      case "session/authenticate": {
        const p = objectParams(params);
        const s = session(p);
        // An empty id asks the agent to try again after a sign-in elsewhere.
        const methodId = boundedString(p.methodId, 0, MAX_AUTH_METHOD_ID_CHARS, "methodId");
        if (!s.authenticate) throw new RpcError(METHOD_NOT_FOUND, "this agent cannot sign in");
        await s.authenticate(methodId);
        return {};
      }
      case "agent/listSessions": {
        const { agent, cwd } = parseToolParams(params);
        if (!extra.tools) throw new RpcError(METHOD_NOT_FOUND, "this sidecar cannot list sessions");
        return await extra.tools.listSessions(agent, cwd);
      }
      case "agent/authStatus": {
        const { agent, cwd } = parseToolParams(params);
        return await account.authStatus(agent, cwd);
      }
      case "agent/signIn": {
        const { agent, cwd } = parseToolParams(params);
        const p = objectParams(params);
        const methodId = boundedString(p.methodId, 1, MAX_AUTH_METHOD_ID_CHARS, "methodId");
        await account.signIn(agent, cwd, methodId);
        return {};
      }
      case "agent/logout": {
        const { agent, cwd } = parseToolParams(params);
        return await account.logout(agent, cwd);
      }
      case "agent/describe": {
        const { agent, cwd } = parseToolParams(params);
        if (!extra.tools)
          throw new RpcError(METHOD_NOT_FOUND, "this sidecar cannot describe agents");
        return await extra.tools.describe(agent, cwd);
      }
      case "config/resolve": {
        const cwd = absolutePath(objectParams(params).cwd, "cwd");
        if (!extra.config)
          throw new RpcError(METHOD_NOT_FOUND, "this sidecar cannot read settings");
        return await extra.config.resolve(cwd);
      }
      case "session/close": {
        const p = objectParams(params);
        const key = requireString(p, "sessionKey");
        session(p);
        await closeSession(key, sessions.get(key) as Entry, "closed by client");
        return {};
      }
      default:
        throw new RpcError(METHOD_NOT_FOUND, `unknown method ${method}`);
    }
  }

  return {
    async closeAll() {
      const closing = [...sessions].map(([key, entry]) =>
        closeSession(key, entry, "sidecar shutting down", { quitting: true }),
      );
      await Promise.allSettled([...closing, extra.stopAgents?.()]);
    },
    processReport(r) {
      const params = { pid: r.pid, startMs: r.startMs, running: r.running };
      safeWrite(encode({ jsonrpc: "2.0", method: "agent/process", params }));
    },
    async handle(line) {
      let msg: Record<string, unknown> | undefined;
      try {
        const parsed: unknown = JSON.parse(line);
        if (isObject(parsed)) msg = parsed;
      } catch {}
      if (!msg || !isString(msg.method)) {
        const error = { code: INVALID_REQUEST, message: "invalid request" };
        safeWrite(encode({ jsonrpc: "2.0", id: null, error }));
        return;
      }
      const id = msg.id;
      try {
        const result = await dispatch(msg.method, msg.params);
        if (id !== undefined) safeWrite(encode({ jsonrpc: "2.0", id, result }));
      } catch (e) {
        const code = e instanceof RpcError ? e.code : BACKEND_ERROR;
        const message = e instanceof Error ? e.message : String(e);
        if (id !== undefined) {
          safeWrite(encode({ jsonrpc: "2.0", id, error: { code, message } }));
        }
      }
    },
  };
}
