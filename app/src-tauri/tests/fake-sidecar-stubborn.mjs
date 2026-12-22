import { spawn } from "node:child_process";
import { writeSync } from "node:fs";
import { createInterface } from "node:readline";

const send = (msg) => writeSync(1, `${JSON.stringify(msg)}\n`);

// Keeps running after stdin closes, like a sidecar stuck in cleanup.
setInterval(() => {}, 1000);

createInterface({ input: process.stdin }).on("line", (line) => {
  const { id, method, params = {} } = JSON.parse(line);
  const key = params.sessionKey;
  if (method === "session/start") {
    send({ jsonrpc: "2.0", id, result: { sessionKey: key } });
    const child = spawn("sleep", ["300"], { stdio: "ignore" });
    const text = JSON.stringify({ self: process.pid, grandchild: child.pid });
    return send({
      jsonrpc: "2.0",
      method: "session/event",
      params: { sessionKey: key, event: { kind: "notice", text } },
    });
  }
  send({ jsonrpc: "2.0", id, result: method === "initialize" ? { protocolVersion: 1 } : {} });
});
