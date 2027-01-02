import type { AgentBackend, AgentSession } from "../backend.js";
import { SESSION_CLOSED } from "../claude/mcp.js";
import type { AgentEvent, AgentLaunch, Feature, StartParams } from "../protocol.js";
import {
  type AgentConnection,
  type ConnectionDeps,
  checkVersion,
  INITIALIZE_PARAMS,
  openAgent,
  RpcError,
} from "./connection.js";
import { isObject } from "./decode.js";
import { decodeAgentInfo, decodeAuthMethods, decodeCapabilities } from "./decode-common.js";
import { createMapper, createPipe } from "./map.js";
import { createSettings } from "./options.js";
import { createRequests } from "./requests.js";
import { createSignIn, needsSignIn } from "./signin.js";
import {
  MAX_HELD_PROMPT_BYTES,
  MAX_HELD_PROMPTS,
  MAX_PENDING_WRITE_BYTES,
  SESSION_ID,
  STDERR_TAIL_CHARS,
  TEXT,
  TIMEOUTS_MS,
  type Timeouts,
} from "./types.js";
import { clientVersion } from "./version.js";

const BACKEND_ERROR = -32000;
const METHOD_NOT_FOUND = -32601;
const PERMISSION = "session/request_permission";
const CLOSED_BY_USER = "closed by user";
/**
 * The session opens a moment after `start` answers, so what the agent writes right after
 * `initialize` arrives before the opening's answer and counts as the opening.
 */
const OPEN_AFTER_MS = 25;
/** Room for `session/prompt`'s request around its blocks, the session id included. */
const PROMPT_ENVELOPE_BYTES = 1_024;

const reasonOf = (e: unknown) => (e instanceof Error ? e.message : String(e));

type Deps = ConnectionDeps & { env?: NodeJS.ProcessEnv };

export function createAcpBackend(deps: Deps = {}): AgentBackend {
  return {
    async start(p, emit) {
      const agent = p.agent;
      if (!agent) throw new RpcError(BACKEND_ERROR, "agent is required");
      const timeouts: Timeouts = { ...TIMEOUTS_MS, ...deps.timeouts };
      const conn = openAgent(agent, p.cwd, deps.env ?? process.env, deps);
      const session = createSession(p, agent, conn, emit, timeouts);
      let init: unknown;
      try {
        init = await conn.request(
          "initialize",
          INITIALIZE_PARAMS(clientVersion()),
          timeouts.initialize,
        );
        const refused = checkVersion(init);
        if (refused !== null) throw new RpcError(BACKEND_ERROR, refused);
      } catch (e) {
        await conn.stop();
        throw e instanceof RpcError ? e : new RpcError(BACKEND_ERROR, reasonOf(e));
      }
      session.open(isObject(init) ? init : {});
      return session.api;
    },
  };
}

type Prompt = { blocks: object[]; bytes: number };
type Turn = { startMs: number; ended: boolean; grace?: NodeJS.Timeout };
type TurnEnd = { isError: boolean; text?: string };

function stopOf(result: unknown): TurnEnd {
  switch (isObject(result) ? result.stopReason : undefined) {
    case "refusal":
      return { isError: true, text: TEXT.refused };
    case "max_tokens":
      return { isError: true, text: TEXT.tokenLimit };
    case "max_turn_requests":
      return { isError: true, text: TEXT.turnLimit };
    default:
      return { isError: false };
  }
}

function createSession(
  p: StartParams,
  agent: AgentLaunch,
  conn: AgentConnection,
  emit: (e: AgentEvent) => void,
  timeouts: Timeouts,
) {
  const pipe = createPipe(emit);
  const mapper = createMapper(pipe.push);
  mapper.startPeriod(true);
  // Only what is decoded from `initialize` is kept, never its answer.
  let info = decodeAgentInfo(undefined);
  let authMethods = decodeAuthMethods(undefined);
  let caps = decodeCapabilities(undefined);
  let started = false;
  let ready = false;
  let closing = false;
  let closed = false;
  let sessionId: string | null = p.resumeId ?? null;
  let carried = 0;
  let turn: Turn | null = null;
  const held: Prompt[] = [];
  let heldBytes = 0;
  let stopped: Promise<void> | null = null;

  /** Ends the period's runs and calls; `held` also sends its held state events. */
  const endPeriod = (sendHeld = true) => {
    mapper.endPeriod();
    pipe.flush();
    if (sendHeld) pipe.gate.flushHeld();
  };
  const nextPeriod = (counted: boolean) => {
    if (counted) carried += pipe.gate.counted() + mapper.counted();
    pipe.gate.newPeriod();
    mapper.startPeriod(false);
  };

  const requests = createRequests(pipe.push, mapper.shapeFor);
  const settings = createSettings(pipe.push, (method, params) =>
    conn.request(method, { sessionId, ...params }, timeouts.setting),
  );

  const emitClosed = (reason: string) => {
    if (closed) return;
    requests.cancelAll();
    closed = true;
    held.length = 0;
    heldBytes = 0;
    if (turn) clearTimeout(turn.grace);
    pipe.push({ kind: "closed", reason });
  };

  const fail = (reason: string, output?: string) => {
    if (closed || closing) return;
    pipe.push({ kind: "error", message: reason, ...(output ? { output } : {}) });
    emitClosed(reason);
    void stop();
  };

  conn.onNotification((_method, params) => {
    if (closed) return;
    const u = isObject(params) ? params.update : undefined;
    const kind = isObject(u) ? u.sessionUpdate : undefined;
    if (kind === "config_option_update" && isObject(u)) return settings.update(u.configOptions);
    mapper.update(u);
    if (kind === "current_mode_update" && isObject(u)) settings.modeUpdate(u.currentModeId);
  });
  conn.onRequest(async (method, params) => {
    if (method !== PERMISSION) throw new RpcError(METHOD_NOT_FOUND, "Method not found");
    return requests.ask(params, closed || closing ? null : sessionId);
  });
  conn.onExit((reason) => {
    if (!started || closed || closing) return;
    const output = conn.stderrTail(STDERR_TAIL_CHARS);
    if (turn && !turn.ended) endTurn({ isError: true, text: reason }, false);
    else endPeriod();
    fail(reason, output);
  });

  const endTurn = (end: TurnEnd, next: boolean) => {
    const t = turn;
    if (!t || t.ended) return;
    t.ended = true;
    clearTimeout(t.grace);
    endPeriod();
    const n = carried + pipe.gate.counted() + mapper.counted();
    carried = 0;
    const cost = mapper.cost();
    let text = end.text;
    if (n > 0) text = text === undefined ? TEXT.notShown(n).trim() : text + TEXT.notShown(n);
    turn = null;
    pipe.push({
      kind: "turnEnd",
      isError: end.isError,
      durationMs: Date.now() - t.startMs,
      ...(cost === undefined ? {} : { costUsd: cost }),
      ...(text === undefined ? {} : { text }),
    });
    nextPeriod(false);
    if (next) sendNext();
  };

  const sendPrompt = (blocks: object[]) => {
    endPeriod();
    nextPeriod(true);
    const t: Turn = { startMs: Date.now(), ended: false };
    turn = t;
    conn.request("session/prompt", { sessionId, prompt: blocks }, null).then(
      (result) => {
        if (!t.ended && !closed && !closing) endTurn(stopOf(result), true);
      },
      (e: unknown) => {
        if (!t.ended && !closed && !closing) endTurn({ isError: true, text: reasonOf(e) }, true);
      },
    );
  };

  const sendNext = () => {
    if (!ready || turn || closed || closing) return;
    const next = held.shift();
    if (!next) return;
    heldBytes -= next.bytes;
    sendPrompt(next.blocks);
  };

  const becomeReady = (result: Record<string, unknown>) => {
    endPeriod(false);
    const { model, mode } = settings.fromAnswer(result);
    const features: Feature[] = [];
    if (caps.images) features.push("images");
    if (settings.hasModes()) features.push("agentModes");
    if (Array.isArray(result.configOptions) && result.configOptions.length > 0)
      features.push("options");
    ready = true;
    pipe.push({
      kind: "ready",
      agentSessionId: sessionId ?? "",
      model,
      permissionMode: mode ?? "",
      cwd: p.cwd,
      mcpServers: [],
      slashCommands: [],
      agent: { name: info.name ?? agent.name, version: info.version ?? "" },
      features,
    });
    pipe.gate.flushHeld();
    nextPeriod(true);
    settings.emitAll();
    sendNext();
  };

  const opening = async (): Promise<unknown> => {
    const folder = { cwd: p.cwd, mcpServers: [] };
    const resumeId = p.resumeId;
    if (resumeId !== undefined && caps.loadSession)
      return conn.request("session/load", { sessionId: resumeId, ...folder }, timeouts.load);
    if (resumeId !== undefined && caps.resumeSession)
      return conn.request("session/resume", { sessionId: resumeId, ...folder }, timeouts.resume);
    if (resumeId !== undefined) pipe.push({ kind: "notice", text: TEXT.cannotReopen });
    const result = await conn.request("session/new", folder, timeouts.newSession);
    const id = isObject(result) ? result.sessionId : undefined;
    if (typeof id !== "string" || !SESSION_ID.test(id))
      throw new RpcError(BACKEND_ERROR, TEXT.invalidSessionId);
    sessionId = id;
    return result;
  };

  const stop = () => {
    stopped ??= conn.stop();
    return stopped;
  };

  const signIn = createSignIn({
    push: pipe.push,
    methods: () => (agent.connection === undefined ? authMethods : []),
    ...(agent.connection === undefined ? {} : { account: agent.connection }),
    signIn: (methodId) => conn.request("authenticate", { methodId }, timeouts.authenticate),
    async reopen() {
      const answer = await opening();
      if (!closed && !closing) becomeReady(isObject(answer) ? answer : {});
    },
    alive: () => !closed && !closing,
  });
  const live = () => {
    if (closed || closing) throw new RpcError(BACKEND_ERROR, SESSION_CLOSED);
  };

  const api: AgentSession = {
    async prompt(text, extra) {
      if (closed || closing) throw new RpcError(BACKEND_ERROR, SESSION_CLOSED);
      const images = extra?.images ?? [];
      if (images.length > 0 && !caps.images) {
        pipe.push({ kind: "promptBlocked", reason: TEXT.noImages });
        return;
      }
      const blocks: object[] = [
        { type: "text", text },
        ...images.map((i) => ({ type: "image", mimeType: i.mediaType, data: i.data })),
      ];
      const bytes = Buffer.byteLength(JSON.stringify(blocks));
      if (bytes + PROMPT_ENVELOPE_BYTES > MAX_PENDING_WRITE_BYTES) {
        pipe.push({ kind: "promptBlocked", reason: TEXT.promptTooLarge });
        return;
      }
      if (ready && !turn && held.length === 0) return sendPrompt(blocks);
      if (held.length >= MAX_HELD_PROMPTS || heldBytes + bytes > MAX_HELD_PROMPT_BYTES) {
        pipe.push({ kind: "promptBlocked", reason: TEXT.busy });
        return;
      }
      held.push({ blocks, bytes });
      heldBytes += bytes;
    },
    async interrupt() {
      const t = turn;
      const running = t !== null && !t.ended && !closed && !closing;
      if (running) conn.notify("session/cancel", { sessionId });
      requests.cancelAll();
      if (!running || t.grace) return;
      t.grace = setTimeout(() => {
        if (t.ended || closed || closing) return;
        pipe.push({ kind: "notice", text: TEXT.didNotStop });
        endTurn({ isError: false }, false);
        void stop();
      }, timeouts.cancelGrace);
    },
    async setMode() {
      throw new RpcError(METHOD_NOT_FOUND, TEXT.ownModes);
    },
    respond(requestId, r) {
      requests.respond(requestId, r);
    },
    async setAgentMode(modeId) {
      live();
      await settings.setAgentMode(modeId);
    },
    async setConfig(configId, value) {
      live();
      await settings.setConfig(configId, value);
    },
    async setModel(model) {
      live();
      await settings.setModel(model);
    },
    async authenticate(methodId) {
      live();
      await signIn.authenticate(methodId);
    },
    async close(opts) {
      if (closing || closed) {
        await stopped;
        return;
      }
      closing = true;
      requests.cancelAll();
      held.length = 0;
      heldBytes = 0;
      if (turn) clearTimeout(turn.grace);
      if (!opts?.quitting && caps.closeSession && ready && sessionId !== null)
        await conn.request("session/close", { sessionId }, timeouts.close).catch(() => {});
      await stop();
      emitClosed(CLOSED_BY_USER);
    },
  };

  return {
    api,
    open(result: Record<string, unknown>) {
      info = decodeAgentInfo(result.agentInfo);
      authMethods = decodeAuthMethods(result.authMethods);
      caps = decodeCapabilities(result.agentCapabilities);
      started = true;
      setTimeout(() => {
        if (closed || closing) return;
        opening().then(
          (answer) => {
            if (!closed && !closing) becomeReady(isObject(answer) ? answer : {});
          },
          (e: unknown) => {
            if (closed || closing) return;
            if (needsSignIn(e)) signIn.ask();
            else fail(reasonOf(e));
          },
        );
      }, OPEN_AFTER_MS);
    },
  };
}
