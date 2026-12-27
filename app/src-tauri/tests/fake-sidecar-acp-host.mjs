// A sidecar for the host's agent tests. FAKE_LOG names a file that gets one JSON line per request
// and, first, the loader variable names it was started with. FAKE_DELAYS maps a method to the
// milliseconds before its answer (session/start only when it carries an agent). FAKE_PROCESSES
// lists { pid, startMs } pairs: "process" reports them, FAKE_REPORT_AT_START reports them when a
// session starts, and the prompt "exit" ends the sidecar. FAKE_LISTED, a JSON list of session ids,
// makes agent/listSessions answer as a listing agent does, with those sessions in the given cwd.
import { appendFileSync, writeSync } from "node:fs";
import { createInterface } from "node:readline";

const send = (msg) => writeSync(1, `${JSON.stringify(msg)}\n`);
const reply = (id, result) => send({ jsonrpc: "2.0", id, result });
const event = (sessionKey, ev) =>
  send({ jsonrpc: "2.0", method: "session/event", params: { sessionKey, event: ev } });
const notice = (key, text) => event(key, { kind: "notice", text });
const turnEnd = (key) => event(key, { kind: "turnEnd", isError: false, durationMs: 1 });
const log = (entry) =>
  process.env.FAKE_LOG && appendFileSync(process.env.FAKE_LOG, `${JSON.stringify(entry)}\n`);

const delays = JSON.parse(process.env.FAKE_DELAYS ?? "{}");
const processes = JSON.parse(process.env.FAKE_PROCESSES ?? "[]");
const MIB = 1024 * 1024;

const DESCRIPTION = {
  agent: { name: "Fake agent", version: "0.0.0-fake" },
  features: ["images", "listSessions"],
  authMethods: [{ id: "fake-method", name: "Fake sign-in", description: null, terminal: false }],
  extra: { nested: [1, "two", null, true] },
};

const loaderNames = Object.keys(process.env).filter((name) =>
  /^(NODE_OPTIONS|PEROUN_AGENT_ENV_.*)$/i.test(name),
);
log({
  kind: "env",
  vars: Object.fromEntries(loaderNames.map((name) => [name, process.env[name]])),
});

const report = (r) => send({ jsonrpc: "2.0", method: "agent/process", params: r });

function prompt(key, text) {
  if (text === "exit") process.exit(0);
  if (text === "modes") {
    const set = (mode) => ({ type: "setMode", mode, destination: "session" });
    event(key, {
      kind: "permissionRequest",
      requestId: "fake-r1",
      toolName: "Bash",
      input: {},
      canAllowAlways: true,
      suggestions: [set("bypassPermissions"), set("plan")],
    });
    event(key, { kind: "modeChanged", mode: "bypassPermissions" });
    event(key, {
      kind: "agentModes",
      current: "bypassPermissions",
      configId: null,
      modes: [
        { id: "bypassPermissions", name: "Fake bypass", description: null },
        { id: "fake-yolo", name: "Fake yolo", description: "fake" },
      ],
    });
  }
  if (text === "burst") {
    for (let i = 0; i < 100; i++) {
      const head = `burst-${String(i).padStart(3, "0")}:`;
      notice(key, head + "x".repeat(MIB - head.length));
    }
  }
  if (text === "process") {
    for (const p of processes) report({ pid: p.pid, startMs: p.startMs, running: true });
    if (processes[0]) {
      const [first] = processes;
      report({ pid: first.pid, startMs: first.startMs, running: false });
    }
  }
  notice(key, `${text} done`);
  turnEnd(key);
}

const LISTING = (cwd) => ({
  sessions: [{ sessionId: "fake-listed-1", cwd, title: "Fake listed session", updatedMs: 1 }],
  truncated: false,
  dropped: 0,
});

const listed = process.env.FAKE_LISTED && JSON.parse(process.env.FAKE_LISTED);
const SUPPORTED = (cwd) => ({
  supported: true,
  sessions: listed.map((sessionId) => ({
    sessionId,
    cwd,
    title: `Fake ${sessionId}`,
    updatedMs: 1,
  })),
  truncated: false,
  dropped: 0,
});

function answer(id, method, params) {
  const key = params.sessionKey;
  if (method === "initialize")
    return reply(id, { protocolVersion: 1, backends: ["claude", "acp"] });
  if (method === "session/start") {
    reply(id, { sessionKey: key });
    event(key, {
      kind: "ready",
      agentSessionId: params.agent ? `fake-acp-${key}` : `agent-${key}`,
      model: "fake",
      permissionMode: "default",
      cwd: params.cwd ?? "",
      mcpServers: [],
      slashCommands: [],
    });
    if (process.env.FAKE_REPORT_AT_START) {
      for (const p of processes) report({ pid: p.pid, startMs: p.startMs, running: true });
    }
    return;
  }
  if (method === "session/prompt") {
    reply(id, {});
    return prompt(key, params.text);
  }
  if (method === "agent/describe") return reply(id, DESCRIPTION);
  if (method === "agent/listSessions")
    return reply(id, listed ? SUPPORTED(params.cwd) : LISTING(params.cwd));
  reply(id, {});
  if (method === "session/close") event(key, { kind: "closed", reason: "closed" });
}

function handle(line) {
  const msg = JSON.parse(line);
  const { id, method, params = {} } = msg;
  log({ kind: "request", method, params });
  const wait = method === "session/start" && !params.agent ? 0 : (delays[method] ?? 0);
  if (wait > 0) setTimeout(() => answer(id, method, params), wait);
  else answer(id, method, params);
}

createInterface({ input: process.stdin })
  .on("line", (line) => line.trim() && handle(line))
  .on("close", () => process.exit(0));
