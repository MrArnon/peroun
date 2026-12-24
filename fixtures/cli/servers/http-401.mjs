#!/usr/bin/env node
// HTTP MCP endpoint for tests: every MCP request gets 401 with a WWW-Authenticate header, and
// OAuth discovery and client registration answer just enough for the agent to ask for sign-in.
// Logs the Authorization header it receives to the file named by FAKE_LOG.
// Usage: node http-401.mjs <port> (0 picks a free port, printed on stdout).
import fs from "node:fs";
import http from "node:http";

const log = process.env.FAKE_LOG;
const port = Number(process.argv[2] ?? 0);
const json = (res, code, body, headers = {}) => {
  res.writeHead(code, { "Content-Type": "application/json", ...headers });
  res.end(JSON.stringify(body));
};
const server = http.createServer((req, res) => {
  if (log) {
    const auth = req.headers.authorization ?? "-";
    fs.appendFileSync(log, `${req.method} ${req.url} Authorization=${auth}\n`);
  }
  const host = `http://127.0.0.1:${server.address().port}`;
  const path = (req.url ?? "/").split("?")[0];
  if (path.startsWith("/.well-known/oauth-protected-resource")) {
    return json(res, 200, { resource: host, authorization_servers: [host] });
  }
  if (path === "/.well-known/oauth-authorization-server") {
    return json(res, 200, {
      issuer: host,
      authorization_endpoint: `${host}/authorize`,
      token_endpoint: `${host}/token`,
      registration_endpoint: `${host}/register`,
      response_types_supported: ["code"],
      code_challenge_methods_supported: ["S256"],
    });
  }
  if (path === "/register" && req.method === "POST") {
    return json(res, 201, { client_id: "demo-client", redirect_uris: [] });
  }
  if (path.startsWith("/.well-known/")) return json(res, 404, { error: "not found" });
  return json(
    res,
    401,
    { error: "unauthorized" },
    {
      "WWW-Authenticate": `Bearer realm="demo", resource_metadata="${host}/.well-known/oauth-protected-resource"`,
    },
  );
});
server.listen(port, "127.0.0.1", () => {
  process.stdout.write(`${server.address().port}\n`);
});
