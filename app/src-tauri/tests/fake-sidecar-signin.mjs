// A sidecar for the sign-in tests. FAKE_LOG gets one JSON line per request. A session/start that
// carries an agent emits, in order, one authRequired event per entry of FAKE_AUTH_EVENTS (a JSON
// list of method lists). agent/describe answers FAKE_DESCRIPTION, agent/authStatus
// FAKE_AUTH_STATUS and agent/logout FAKE_LOGOUT (JSON each).
import { appendFileSync, writeSync } from "node:fs";
import { createInterface } from "node:readline";

const send = (msg) => writeSync(1, `${JSON.stringify(msg)}\n`);
const reply = (id, result) => send({ jsonrpc: "2.0", id, result });
const event = (sessionKey, ev) =>
  send({ jsonrpc: "2.0", method: "session/event", params: { sessionKey, event: ev } });
const log = (entry) =>
  process.env.FAKE_LOG && appendFileSync(process.env.FAKE_LOG, `${JSON.stringify(entry)}\n`);
const json = (name, fallback) => (process.env[name] ? JSON.parse(process.env[name]) : fallback);

const authEvents = json("FAKE_AUTH_EVENTS", []);
const description = json("FAKE_DESCRIPTION", {
  protocolVersion: 1,
  name: "fake-agent",
  version: "0.0.0-fake",
  loadSession: false,
  listSessions: false,
  resumeSession: false,
  closeSession: false,
  images: false,
  authStatus: false,
  logout: false,
  authMethods: [],
});
const authStatus = json("FAKE_AUTH_STATUS", { state: "notDeclared", account: null });
const logout = json("FAKE_LOGOUT", { supported: false });

function answer(id, method, params) {
  if (method === "initialize")
    return reply(id, { protocolVersion: 1, backends: ["claude", "acp"] });
  if (method === "session/start") {
    reply(id, { sessionKey: params.sessionKey });
    if (params.agent) {
      for (const methods of authEvents) event(params.sessionKey, { kind: "authRequired", methods });
    }
    return;
  }
  if (method === "agent/describe") return reply(id, description);
  if (method === "agent/authStatus") return reply(id, authStatus);
  if (method === "agent/logout") return reply(id, logout);
  reply(id, {});
  if (method === "session/close") event(params.sessionKey, { kind: "closed", reason: "closed" });
}

createInterface({ input: process.stdin })
  .on("line", (line) => {
    if (!line.trim()) return;
    const { id, method, params = {} } = JSON.parse(line);
    log({ kind: "request", method, params });
    answer(id, method, params);
  })
  .on("close", () => process.exit(0));
