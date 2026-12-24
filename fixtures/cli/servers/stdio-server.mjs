#!/usr/bin/env node
// Minimal stdio MCP server for tests: answers initialize and tools/list.
// Logs the names and values of FAKE_* variables to the file named by FAKE_LOG.
import fs from "node:fs";
import readline from "node:readline";

const log = process.env.FAKE_LOG;
if (log) {
  const seen = Object.keys(process.env)
    .filter((k) => k.startsWith("FAKE_") && k !== "FAKE_LOG")
    .sort()
    .map((k) => `${k}=${process.env[k]}`);
  fs.appendFileSync(log, `start ${seen.join(" ")}\n`);
}

const send = (msg) => process.stdout.write(`${JSON.stringify(msg)}\n`);
const rl = readline.createInterface({ input: process.stdin });
rl.on("line", (line) => {
  let req;
  try {
    req = JSON.parse(line);
  } catch {
    return;
  }
  if (req.id === undefined) return;
  if (req.method === "initialize") {
    send({
      jsonrpc: "2.0",
      id: req.id,
      result: {
        protocolVersion: req.params?.protocolVersion ?? "2025-06-18",
        capabilities: { tools: {} },
        serverInfo: { name: "demo-stdio", version: "0.1.0" },
      },
    });
  } else if (req.method === "tools/list") {
    send({
      jsonrpc: "2.0",
      id: req.id,
      result: {
        tools: [{ name: "echo", description: "Echo text", inputSchema: { type: "object" } }],
      },
    });
  } else {
    send({ jsonrpc: "2.0", id: req.id, error: { code: -32601, message: "method not found" } });
  }
});
