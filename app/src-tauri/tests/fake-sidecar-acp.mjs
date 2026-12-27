// A sidecar that reports two agent processes as started and one as ended when a session starts,
// then sends that session one notice. The pids cannot exist on Unix, and the start times are
// decades old, so nothing that ends recorded processes can reach a real one.
import { writeSync } from "node:fs";
import { createInterface } from "node:readline";

const send = (msg) => writeSync(1, `${JSON.stringify(msg)}\n`);
const reply = (id, result) => send({ jsonrpc: "2.0", id, result });
const processReport = (pid, startMs, running) =>
  send({ jsonrpc: "2.0", method: "agent/process", params: { pid, startMs, running } });

const FIRST = { pid: 4194401, startMs: 1000001 };
const SECOND = { pid: 4194402, startMs: 1000002 };

function handle({ id, method, params = {} }) {
  const key = params.sessionKey;
  if (method === "initialize")
    return reply(id, { protocolVersion: 1, backends: ["claude", "acp"] });
  reply(id, method === "session/start" ? { sessionKey: key } : {});
  if (method === "session/start") {
    processReport(FIRST.pid, FIRST.startMs, true);
    processReport(SECOND.pid, SECOND.startMs, true);
    processReport(FIRST.pid, FIRST.startMs, false);
    send({
      jsonrpc: "2.0",
      method: "session/event",
      params: { sessionKey: key, event: { kind: "notice", text: "fake notice after the reports" } },
    });
  }
  if (method === "session/close") {
    send({
      jsonrpc: "2.0",
      method: "session/event",
      params: { sessionKey: key, event: { kind: "closed", reason: "closed" } },
    });
  }
}

createInterface({ input: process.stdin })
  .on("line", (line) => line.trim() && handle(JSON.parse(line)))
  .on("close", () => process.exit(0));
