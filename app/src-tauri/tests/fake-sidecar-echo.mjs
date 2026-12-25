// A sidecar that reports every request as a notice. A model or prompt named "fail" gets an
// error reply. FAKE_GRANDCHILD starts a Node child that never ends, and FAKE_STUBBORN keeps
// running after stdin closes.
import { spawn } from "node:child_process";
import { writeSync } from "node:fs";
import { createInterface } from "node:readline";

const send = (msg) => writeSync(1, `${JSON.stringify(msg)}\n`);
const reply = (id, result) => send({ jsonrpc: "2.0", id, result });
const event = (sessionKey, ev) =>
  send({ jsonrpc: "2.0", method: "session/event", params: { sessionKey, event: ev } });
const notice = (key, text) => event(key, { kind: "notice", text });

if (process.env.FAKE_STUBBORN) setInterval(() => {}, 1000);

const ready = (key, cwd) => ({
  kind: "ready",
  agentSessionId: `agent-${key}`,
  model: "fake",
  permissionMode: "default",
  cwd,
  mcpServers: [],
  slashCommands: [],
});

function start(id, key, params) {
  reply(id, { sessionKey: key });
  const report = { method: "session/start", params, self: process.pid };
  if (process.env.FAKE_GRANDCHILD) {
    const child = spawn(process.execPath, ["-e", "setInterval(() => {}, 1000)"], {
      stdio: "ignore",
      windowsHide: true,
    });
    report.grandchild = child.pid;
  }
  notice(key, JSON.stringify(report));
  event(key, ready(key, params.cwd ?? ""));
}

function handle({ id, method, params = {} }) {
  const key = params.sessionKey;
  if (method === "initialize") return reply(id, { protocolVersion: 1, backends: ["claude"] });
  if (method === "session/start") return start(id, key, params);
  notice(key, JSON.stringify({ method, params }));
  if (params.model === "fail" || params.text === "fail") {
    return send({ jsonrpc: "2.0", id, error: { code: -32000, message: "refused by the fake" } });
  }
  reply(id, {});
  if (method === "session/prompt") event(key, { kind: "turnEnd", isError: false, durationMs: 1 });
  if (method === "session/close") event(key, { kind: "closed", reason: "closed" });
}

createInterface({ input: process.stdin })
  .on("line", (line) => line.trim() && handle(JSON.parse(line)))
  .on("close", () => process.env.FAKE_STUBBORN || process.exit(0));
