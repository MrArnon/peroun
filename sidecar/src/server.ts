import type { AgentBackend, AgentSession } from "./backend.js";
import { FORK_FAILED, FORK_NOT_SAVED, FORK_NOT_STARTED } from "./claude/checkpoints.js";
import { isMessageId, parseImages } from "./claude/content.js";
import { MAX_LIVE_ROWS, SESSION_CLOSED } from "./claude/mcp.js";
import { isTaskId } from "./claude/tasks.js";
import {
  type AgentEvent,
  type AgentResponse,
  encode,
  isEffortLevel,
  isPermissionMode,
  type PermissionMode,
  type PromptImage,
  type StartParams,
} from "./protocol.js";

const METHOD_NOT_FOUND = -32601;
const INVALID_PARAMS = -32602;
const BACKEND_ERROR = -32000;
const INVALID_REQUEST = -32600;

class RpcError extends Error {
  constructor(
    readonly code: number,
    message: string,
  ) {
    super(message);
  }
}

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

function parseStart(params: unknown): StartParams {
  const p = objectParams(params);
  const out = {
    sessionKey: requireString(p, "sessionKey"),
    cwd: requireString(p, "cwd"),
    claudePath: requireString(p, "claudePath"),
  } as StartParams;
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
  return out;
}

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

export function createServer(
  backend: AgentBackend,
  write: (line: string) => void,
): { handle(line: string): Promise<void>; closeAll(): Promise<void> } {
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

  async function closeSession(key: string, entry: Entry, reason: string): Promise<void> {
    entry.open = false;
    sessions.delete(key);
    try {
      await entry.session?.close();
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
        return { protocolVersion: 1, backends: ["claude"] };
      case "session/start": {
        const p = parseStart(params);
        if (sessions.has(p.sessionKey)) throw new RpcError(INVALID_PARAMS, "sessionKey in use");
        const entry: Entry = { open: true };
        sessions.set(p.sessionKey, entry);
        try {
          entry.session = await backend.start(p, (e) => {
            if (entry.open) notify(p.sessionKey, e);
          });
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
        await s.setMode(parseMode(p.mode));
        return {};
      }
      case "session/setModel": {
        const p = objectParams(params);
        const s = session(p);
        const model = requireString(p, "model");
        if (!/^[^\s\p{Cc}]{1,200}$/u.test(model)) {
          throw new RpcError(INVALID_PARAMS, "model is not a model id");
        }
        if (!s.setModel) throw new RpcError(METHOD_NOT_FOUND, "this backend cannot change models");
        await s.setModel(model);
        return {};
      }
      case "session/setEffort": {
        const p = objectParams(params);
        const s = session(p);
        const level = p.level;
        if (!isEffortLevel(level)) throw new RpcError(INVALID_PARAMS, "unknown effort level");
        if (!s.setEffort) throw new RpcError(METHOD_NOT_FOUND, "this backend cannot set effort");
        await s.setEffort(level);
        return {};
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
        if (p.toolUseId !== undefined && !isTaskId(p.toolUseId)) {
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
      await Promise.allSettled(
        [...sessions].map(([key, entry]) => closeSession(key, entry, "sidecar shutting down")),
      );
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
