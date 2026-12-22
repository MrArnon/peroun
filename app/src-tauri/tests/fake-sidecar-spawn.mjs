import { spawn } from "node:child_process";
import { writeSync } from "node:fs";
import { createInterface } from "node:readline";

const send = (msg) => writeSync(1, `${JSON.stringify(msg)}\n`);
const reply = (id, result) => send({ jsonrpc: "2.0", id, result });
const notice = (sessionKey, text) =>
  send({
    jsonrpc: "2.0",
    method: "session/event",
    params: { sessionKey, event: { kind: "notice", text } },
  });

createInterface({ input: process.stdin })
  .on("line", (line) => {
    const { id, method, params = {} } = JSON.parse(line);
    const key = params.sessionKey;
    if (method === "initialize") return reply(id, { protocolVersion: 1, backends: ["claude"] });
    if (method === "session/start") {
      reply(id, { sessionKey: key });
      const env = {};
      for (const [k, v] of Object.entries(process.env)) {
        if (/^(PATH|CLAUDECODE|CLAUDE_CODE_.*|CLAUDE_CONFIG_DIR)$/i.test(k)) env[k] = v;
      }
      const child = spawn("sleep", ["300"], { stdio: "ignore" });
      return notice(key, JSON.stringify({ env, grandchild: child.pid }));
    }
    if (method === "session/prompt") {
      reply(id, {});
      if (params.text === "crash") process.exit(3);
      return;
    }
    reply(id, {});
  })
  .on("close", () => process.exit(0));
