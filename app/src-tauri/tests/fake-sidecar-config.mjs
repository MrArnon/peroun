// The handlers of fake-sidecar.mjs, plus config/resolve answered from a recorded fixture.
import { appendFileSync, readFileSync, realpathSync, writeSync } from "node:fs";
import { dirname, join, resolve, sep } from "node:path";
import { createInterface } from "node:readline";
import { fileURLToPath } from "node:url";

const send = (msg) => writeSync(1, `${JSON.stringify(msg)}\n`);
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

const folders = new Map();
const agents = new Map();

const ready = (key) => ({
  kind: "ready",
  agentSessionId: agents.get(key),
  model: "fake",
  permissionMode: "default",
  cwd: folders.get(key) ?? "",
  mcpServers: [],
  slashCommands: [],
});

const taskInfo = (taskId, status) => ({
  taskId,
  status,
  description: `fake task ${taskId}`,
  kind: "shell",
  subagentType: null,
  toolUseId: `tu-${taskId}`,
  backgrounded: true,
  lastToolName: null,
  summary: null,
  tokens: null,
  toolUses: null,
  durationMs: null,
});

function prompt(id, key, params) {
  const { text } = params;
  reply(id, {});
  if (text === "crash") process.exit(3);
  if (text === "self-turn") {
    event(key, { kind: "textDelta", messageId: "m1", text });
    event(key, turnEnd());
    event(key, ready(key));
    setTimeout(() => event(key, turnEnd()), 300);
    return;
  }
  if (text === "tasks") {
    for (const [taskId, status] of [
      ["t1", "pending"],
      ["t1", "running"],
      ["t2", "running"],
      ["t1", "completed"],
    ]) {
      event(key, { kind: "task", task: taskInfo(taskId, status) });
    }
    event(key, turnEnd());
    return;
  }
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
  const waits = typeof text === "string" && text.endsWith("wait");
  if (!waits && !UNECHOED.has(text)) {
    event(key, { kind: "notice", text: `prompt ${JSON.stringify(echoed(params))}` });
  }
  event(key, { kind: "textDelta", messageId: "m1", text: waits ? "waiting" : text });
  if (waits) setTimeout(() => event(key, turnEnd()), 300);
  else event(key, turnEnd());
}

function realFolder(key) {
  const folder = folders.get(key) ?? "";
  try {
    return realpathSync(folder);
  } catch {
    return folder;
  }
}

function rewindFiles(id, params) {
  const mode = process.env.FAKE_REWIND ?? "";
  const none = {
    canRewind: true,
    error: null,
    filesChanged: [],
    insertions: 0,
    deletions: 0,
    skipped: 0,
  };
  if (mode === "refuse") {
    return reply(id, { ...none, canRewind: false, error: "\u001b[31mno checkpoint" });
  }
  const folder = realFolder(params.sessionKey);
  // The agent's real run names the files too, as absolute canonical paths.
  if (params.dryRun !== true && mode === "named") {
    return reply(id, { ...none, filesChanged: [join(folder, "src", "alpha.ts")] });
  }
  if (params.dryRun !== true) return reply(id, { ...none, skipped: mode === "skip" ? 2 : 0 });
  if (mode === "empty") return reply(id, none);
  if (mode === "capped") {
    const capped = Array.from({ length: 200 }, (_, i) => join(folder, `gen-${i}.ts`));
    return reply(id, { ...none, filesChanged: capped, filesTotal: 350, insertions: 1 });
  }
  const files =
    mode === "many"
      ? Array.from({ length: 40 }, (_, i) =>
          join(folder, "src", `file-${String(i + 1).padStart(2, "0")}.ts`),
        )
      : [join(folder, "src", "alpha.ts"), resolve(sep, "elsewhere", "gamma.txt")];
  return reply(id, { ...none, filesChanged: files, insertions: 12, deletions: 40 });
}

function agentCall(id, method, params) {
  event(params.sessionKey, { kind: "notice", text: `call ${JSON.stringify({ method, params })}` });
  if (method === "session/rewindFiles") return rewindFiles(id, params);
  if (method === "session/fork") {
    const forkId = process.env.FAKE_FORK_ID ?? "fake-fork-0001";
    return reply(id, { agentSessionId: forkId === "none" ? null : forkId });
  }
  if (method === "session/backgroundTasks") return reply(id, { moved: params.toolUseId === "tu1" });
  return reply(id, {});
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

const FIXTURES = join(
  dirname(fileURLToPath(import.meta.url)),
  "..",
  "..",
  "..",
  "fixtures",
  "config",
  "provenance",
);

function log(method, params) {
  const file = process.env.PEROUN_FAKE_LOG;
  if (!file) return;
  appendFileSync(file, `${JSON.stringify({ method, cwd: params.cwd ?? null })}\n`);
}

function keysOf(value, path, out) {
  const leaf = path.length > 0 && (path[0] === "hooks" ? path.length === 2 : false);
  if (leaf || value === null || typeof value !== "object" || Array.isArray(value)) {
    out.push(path.join("."));
    return out;
  }
  for (const [k, v] of Object.entries(value)) keysOf(v, [...path, k], out);
  return out;
}

// Windows reads a path without a drive as relative, so the fake gives the fixture's paths one.
const shown = (path) =>
  typeof path !== "string" ? null : process.platform === "win32" ? `C:${path}` : path;

function provenance() {
  const name = process.env.PEROUN_FAKE_PROVENANCE ?? "levels";
  const raw = JSON.parse(readFileSync(join(FIXTURES, `${name}.json`), "utf8"));
  const eff = raw.effective ?? {};
  const text = (v) => (typeof v === "string" ? v : null);
  return {
    tiers: (raw.sources ?? []).map((s) => ({
      source: s.source,
      path: shown(s.path),
      keys: keysOf(s.settings ?? {}, [], []),
    })),
    effective: {
      model: text(eff.model),
      envModel: text(eff.env?.ANTHROPIC_MODEL),
      defaultMode: text(eff.permissions?.defaultMode),
      outputStyle: text(eff.outputStyle),
      disableAllHooks: eff.disableAllHooks === true,
      managedHooksOnly: eff.allowManagedHooksOnly === true,
      managedRulesOnly: eff.allowManagedPermissionRulesOnly === true,
    },
    error: null,
  };
}

function handle(msg) {
  const { id, method, params = {} } = msg;
  const key = params.sessionKey;
  log(method, params);
  switch (method) {
    case "config/resolve":
      if (process.env.PEROUN_FAKE_SILENT === "1") return;
      return reply(id, provenance());
    case "initialize":
      return reply(id, { protocolVersion: 1, backends: ["claude"] });
    case "session/start":
      folders.set(key, params.cwd ?? "");
      agents.set(key, params.resumeId ?? `agent-${key}`);
      reply(id, { sessionKey: key });
      return event(key, ready(key));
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
    case "session/rewindFiles":
    case "session/fork":
    case "session/stopTask":
    case "session/backgroundTasks":
      return agentCall(id, method, params);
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
