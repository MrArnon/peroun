// A scripted protocol agent for tests: node fake-agent.mjs <scenario.json>. No dependencies.
// The scenario's keys are described in README.md beside this file.
import { spawn } from "node:child_process";
import { appendFileSync, readFileSync } from "node:fs";
import { resolve } from "node:path";

const scenario = process.argv[2] ? JSON.parse(readFileSync(process.argv[2], "utf8")) : {};
const logPath = scenario.log ? resolve(scenario.log) : null;
const DEFAULT_INITIALIZE = {
  protocolVersion: 1,
  agentCapabilities: {
    loadSession: true,
    promptCapabilities: { image: true, audio: false, embeddedContext: false },
    mcpCapabilities: { http: false, sse: false },
    sessionCapabilities: { list: {}, resume: {}, close: {} },
  },
  authMethods: [],
  agentInfo: { name: "fake-agent", version: "0.0.1" },
};
const DEFAULT_SESSION = { sessionId: "s-1" };
const AUTH_REQUIRED = { code: -32000, message: "Authentication required" };

const log = (entry) => {
  if (logPath) appendFileSync(logPath, `${JSON.stringify(entry)}\n`);
};
if (scenario.logEnv) log({ env: process.env });

const send = (message) =>
  process.stdout.write(`${JSON.stringify({ jsonrpc: "2.0", ...message })}\n`);
// Each character U+0000 to U+00FF is one byte, so a scenario can write any bytes.
const writeRaw = (raw) => process.stdout.write(Buffer.from(raw, "latin1"));
const sleep = (ms) => new Promise((done) => setTimeout(done, ms));

const initialize = scenario.initialize ?? DEFAULT_INITIALIZE;
const session = scenario.session ?? DEFAULT_SESSION;
const sessionId = session.sessionId ?? DEFAULT_SESSION.sessionId;
const authIds = new Set((initialize.authMethods ?? []).map((m) => m.id));
let signedIn = !scenario.authRequired;

let nextId = 1;
const waiting = new Map();
const request = (method, params) => {
  const id = `fake-${nextId++}`;
  send({ id, method, params });
  return new Promise((done) => waiting.set(id, done));
};
const update = (u) => send({ method: "session/update", params: { sessionId, update: u } });

const flood = () => {
  const { count = 0, update: u } = scenario.flood;
  for (let n = 0; n < count; n++) update(u);
};

let turn = null;
const runTurn = async (message) => {
  const me = { cancelled: false };
  turn = me;
  if (scenario.flood && (scenario.flood.when ?? "prompt") === "prompt") await flood();
  for (const step of scenario.turn ?? []) {
    if (me.cancelled) break;
    if ("update" in step) update(step.update);
    else if ("request" in step) {
      const { method, params } = step.request;
      await Promise.race([request(method, { sessionId, ...params }), cancelled(me)]);
    } else if ("delayMs" in step) await Promise.race([sleep(step.delayMs), cancelled(me)]);
    else if ("raw" in step) writeRaw(step.raw);
  }
  if (turn === me) turn = null;
  if (me.cancelled && scenario.ignoreCancel) return;
  reply(message, { stopReason: me.cancelled ? "cancelled" : (scenario.stopReason ?? "end_turn") });
};
const cancelWaiters = new Set();
const cancelled = (me) =>
  new Promise((done) => {
    if (me.cancelled) done();
    else cancelWaiters.add(done);
  });

const reply = (message, result, then) => {
  const error = scenario.errors?.[message.method];
  const delay = scenario.delayMs?.[message.method] ?? 0;
  const out = () => {
    send(error ? { id: message.id, error } : { id: message.id, result });
    then?.();
    if (message.method === scenario.exitOn) setTimeout(() => process.exit(3), 20);
  };
  if (delay > 0) setTimeout(out, delay);
  else out();
};

const afterInitialize = async () => {
  for (const r of scenario.requests ?? []) request(r.method, r.params);
  // Written 10 ms apart, so each part reaches the client as its own read.
  for (const raw of scenario.raw ?? []) {
    writeRaw(raw);
    await sleep(10);
  }
  if (scenario.noRead) {
    process.stdin.pause();
    process.stdin.removeAllListeners("data");
    // A paused input keeps no handle alive, so without this node would exit instead.
    setInterval(() => {}, 60_000);
  }
};

const handle = (message) => {
  log({ received: message });
  const { method } = message;
  if (method === undefined) {
    waiting.get(message.id)?.(message);
    waiting.delete(message.id);
    return;
  }
  if (method === "session/cancel") {
    if (turn) turn.cancelled = true;
    for (const done of cancelWaiters) done();
    cancelWaiters.clear();
    return;
  }
  if (message.id === undefined) return;
  switch (method) {
    case "initialize":
      // Written in the same tick as the answer, so it always comes before any later answer.
      reply(message, initialize, () => {
        if (scenario.flood && scenario.flood.when === "start") flood();
      });
      setTimeout(afterInitialize, 0);
      return;
    case "authenticate":
      if (authIds.has(message.params?.methodId)) {
        signedIn = true;
        reply(message, {});
      } else send({ id: message.id, error: { code: -32602, message: "Unknown method id" } });
      return;
    case "session/new":
    case "session/load":
    case "session/resume":
      if (!signedIn) {
        send({ id: message.id, error: AUTH_REQUIRED });
        return;
      }
      if (method === "session/load") for (const u of scenario.history ?? []) update(u);
      reply(message, method === "session/new" ? session : { ...session, sessionId: undefined });
      return;
    case "session/list": {
      const pages = scenario.sessions ?? [];
      const at = Number(message.params?.cursor ?? 0) || 0;
      const nextCursor = at + 1 < pages.length ? String(at + 1) : undefined;
      reply(message, { sessions: pages[at] ?? [], nextCursor });
      return;
    }
    case "session/prompt":
      runTurn(message);
      return;
    case "session/close":
    case "session/set_mode":
    case "session/set_model":
      reply(message, {});
      return;
    case "session/set_config_option":
      reply(message, { configOptions: session.configOptions ?? [] });
      return;
    default:
      if (scenario.errors?.[method]) reply(message, null);
      else send({ id: message.id, error: { code: -32601, message: "Method not found" } });
  }
};

let partial = Buffer.alloc(0);
const read = (chunk) => {
  partial = Buffer.concat([partial, chunk]);
  for (;;) {
    const end = partial.indexOf(10);
    if (end < 0) return;
    const line = partial.subarray(0, end).toString("utf8").replace(/\r$/, "");
    partial = partial.subarray(end + 1);
    if (line.trim() !== "") handle(JSON.parse(line));
  }
};

if (scenario.stderr > 0) process.stderr.write("e".repeat(scenario.stderr));
if (scenario.ignoreTerm) process.on("SIGTERM", () => {});
if (scenario.child) {
  const child = spawn(process.execPath, ["-e", "setTimeout(() => {}, 600000)"], {
    stdio: "ignore",
    detached: scenario.child === "newGroup" && process.platform !== "win32",
  });
  log({ child: child.pid });
}
process.stdin.on("data", read);
process.stdin.on("end", () => {
  if (scenario.ignoreEof) setInterval(() => {}, 60_000);
  else process.exit(0);
});
