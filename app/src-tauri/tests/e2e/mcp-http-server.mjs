#!/usr/bin/env node
// Streamable HTTP MCP endpoint for tests: answers initialize and tools/list when a bearer token
// is sent, 401 otherwise. Logs each request's Authorization header to the file named by FAKE_LOG.
// Usage: node mcp-http-server.mjs <port> (0 picks a free port, printed on stdout).
import fs from "node:fs";
import http from "node:http";

const log = process.env.FAKE_LOG;
const port = Number(process.argv[2] ?? 0);

const reply = (req) => {
  if (req.method === "initialize") {
    return {
      jsonrpc: "2.0",
      id: req.id,
      result: {
        protocolVersion: req.params?.protocolVersion ?? "2025-06-18",
        capabilities: { tools: {} },
        serverInfo: { name: "demo-http", version: "0.1.0" },
      },
    };
  }
  if (req.method === "tools/list") {
    const tools = [{ name: "echo", description: "Echo text", inputSchema: { type: "object" } }];
    return { jsonrpc: "2.0", id: req.id, result: { tools } };
  }
  if (req.method === "ping") return { jsonrpc: "2.0", id: req.id, result: {} };
  return { jsonrpc: "2.0", id: req.id, error: { code: -32601, message: "method not found" } };
};

const server = http.createServer((req, res) => {
  const auth = req.headers.authorization ?? "-";
  if (log) fs.appendFileSync(log, `${req.method} ${req.url} Authorization=${auth}\n`);
  if (req.method !== "POST") {
    res.writeHead(405, { Allow: "POST" });
    return res.end();
  }
  if (!auth.startsWith("Bearer ")) {
    res.writeHead(401, { "Content-Type": "application/json" });
    return res.end(JSON.stringify({ error: "unauthorized" }));
  }
  let body = "";
  req.setEncoding("utf8");
  req.on("data", (chunk) => {
    body += chunk;
  });
  req.on("end", () => {
    let message;
    try {
      message = JSON.parse(body);
    } catch {
      res.writeHead(400);
      return res.end();
    }
    const batch = Array.isArray(message) ? message : [message];
    const replies = batch.filter((m) => m.id !== undefined).map(reply);
    if (replies.length === 0) {
      res.writeHead(202);
      return res.end();
    }
    res.writeHead(200, { "Content-Type": "application/json", "Mcp-Session-Id": "demo-session" });
    res.end(JSON.stringify(Array.isArray(message) ? replies : replies[0]));
  });
});

server.listen(port, "127.0.0.1", () => {
  process.stdout.write(`${server.address().port}\n`);
});
