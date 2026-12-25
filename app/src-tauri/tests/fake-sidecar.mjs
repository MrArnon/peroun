import { writeSync } from "node:fs";
import { createInterface } from "node:readline";

const send = (msg) => writeSync(1, JSON.stringify(msg) + "\n");
const reply = (id, result) => send({ jsonrpc: "2.0", id, result });
const event = (sessionKey, ev) =>
  send({ jsonrpc: "2.0", method: "session/event", params: { sessionKey, event: ev } });

const turnEnd = () => ({ kind: "turnEnd", isError: false, durationMs: 1 });

// Older tests count a plain prompt's events exactly, so these texts are not echoed.
const UNECHOED = new Set(["alpha", "bravo"]);

const echoed = (params) => ({
  ...params,
  ...(params.images && {
    images: params.images.map((i) => ({ ...i, data: String(i.data ?? "").length })),
  }),
});

function prompt(id, key, params) {
  const { text } = params;
  reply(id, {});
  if (text === "crash") process.exit(3);
  if (text === "ask") {
    event(key, {
      kind: "permissionRequest",
      requestId: "r1",
      toolName: "Bash",
      input: {},
      canAllowAlways: true,
    });
    return;
  }
  if (text !== "wait" && !UNECHOED.has(text)) {
    event(key, { kind: "notice", text: `prompt ${JSON.stringify(echoed(params))}` });
  }
  event(key, { kind: "textDelta", messageId: "m1", text: text === "wait" ? "waiting" : text });
  if (text === "wait") setTimeout(() => event(key, turnEnd()), 300);
  else event(key, turnEnd());
}

const mcpRows = () => [
  {
    name: "alpha",
    status: "connected",
    source: "user",
    scope: "user",
    error: null,
    toolCount: 3,
    serverVersion: "1.2.0",
  },
  {
    name: "beta",
    status: "failed",
    source: "project",
    scope: "project",
    error: process.env.FAKE_MCP_ERROR ?? "Connection closed",
    toolCount: 0,
    serverVersion: null,
  },
];

function mcp(id, method, params) {
  event(params.sessionKey, { kind: "notice", text: `mcp ${JSON.stringify({ method, params })}` });
  if (method === "session/mcpStatus") return reply(id, { servers: mcpRows() });
  if (method === "session/reloadPlugins") {
    return reply(id, {
      held: params.force !== true,
      errorCount: 0,
      mcpAdded: ["plugin:demo:echo"],
      mcpRemoved: [],
    });
  }
  return reply(id, {});
}

function handle(msg) {
  const { id, method, params = {} } = msg;
  const key = params.sessionKey;
  switch (method) {
    case "initialize":
      return reply(id, { protocolVersion: 1, backends: ["claude"] });
    case "session/start":
      reply(id, { sessionKey: key });
      return event(key, {
        kind: "ready",
        agentSessionId: "agent-" + key,
        model: "fake",
        permissionMode: "default",
        cwd: params.cwd ?? "",
        mcpServers: [],
        slashCommands: [],
      });
    case "session/prompt":
      return prompt(id, key, params);
    case "session/respond":
      reply(id, {});
      return event(key, {
        kind: "notice",
        text: `responded ${params.requestId} ${JSON.stringify(params.response)}`,
      });
    case "session/setMode":
      if (params.mode === "hang") return;
      return reply(id, {});
    case "session/interrupt":
      return reply(id, {});
    case "session/mcpStatus":
    case "session/mcpReconnect":
    case "session/mcpToggle":
    case "session/reloadPlugins":
      return mcp(id, method, params);
    case "session/close":
      reply(id, {});
      return event(key, { kind: "closed", reason: "closed" });
    default:
      return send({ jsonrpc: "2.0", id, error: { code: -32601, message: "unknown method" } });
  }
}

createInterface({ input: process.stdin }).on("line", (line) => {
  if (!line.trim()) return;
  let msg;
  try {
    msg = JSON.parse(line);
  } catch {
    return;
  }
  handle(msg);
});
