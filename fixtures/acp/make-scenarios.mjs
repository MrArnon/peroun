// Writes scenarios/*.json for fake-agent.mjs: node fixtures/acp/make-scenarios.mjs
// Every value is invented; folders are under /tmp/alpha.
import { mkdirSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

const out = join(dirname(fileURLToPath(import.meta.url)), "scenarios");
mkdirSync(out, { recursive: true });
const write = (name, value) =>
  writeFileSync(join(out, `${name}.json`), `${JSON.stringify(value, null, 2)}\n`);

const text = (t) => ({ sessionUpdate: "agent_message_chunk", content: { type: "text", text: t } });
const userText = (t) => ({
  sessionUpdate: "user_message_chunk",
  content: { type: "text", text: t },
});
const toolCall = (id, kind, title, extra = {}) => ({
  sessionUpdate: "tool_call",
  toolCallId: id,
  title,
  kind,
  status: "pending",
  ...extra,
});
const done = (id, t) => ({
  sessionUpdate: "tool_call_update",
  toolCallId: id,
  status: "completed",
  content: [{ type: "content", content: { type: "text", text: t } }],
});
const modes = {
  currentModeId: "ask",
  availableModes: [
    { id: "ask", name: "Ask", description: "Asks before each change" },
    { id: "code", name: "Code", description: null },
  ],
};
const configOptions = [
  {
    id: "model",
    name: "Model",
    type: "select",
    category: "model",
    currentValue: "fake-small",
    options: [
      { value: "fake-small", name: "Fake small" },
      { value: "fake-large", name: "Fake large", description: "Slower" },
    ],
  },
  { id: "verbose", name: "Verbose", type: "boolean", category: "other", currentValue: false },
];

write("initialize", {
  initialize: {
    protocolVersion: 1,
    agentCapabilities: { loadSession: false, promptCapabilities: { image: false } },
    authMethods: [],
    agentInfo: { name: "beta-agent", version: "9.9.9" },
  },
});
write("session", {
  session: {
    sessionId: "alpha-1",
    modes,
    configOptions,
    models: {
      currentModelId: "fake-small",
      availableModels: [
        { modelId: "fake-small", name: "Fake small" },
        { modelId: "fake-large", name: "Fake large" },
      ],
    },
  },
});
write("auth-required", {
  authRequired: true,
  initialize: {
    protocolVersion: 1,
    agentCapabilities: { loadSession: true },
    authMethods: [{ id: "fake-login", name: "Fake login", description: "Opens a fake page" }],
    agentInfo: { name: "fake-agent", version: "0.0.1" },
  },
});
write("history", {
  history: [
    userText("List the files in alpha"),
    text("There are two files."),
    toolCall("t-1", "read", "Read /tmp/alpha/one.txt", {
      locations: [{ path: "/tmp/alpha/one.txt" }],
    }),
    done("t-1", "fake contents"),
    text("Done."),
  ],
});
write("sessions", {
  sessions: [
    [
      {
        sessionId: "alpha-1",
        cwd: "/tmp/alpha",
        title: "First fake session",
        updatedAt: "2026-12-01T10:00:00Z",
      },
      { sessionId: "alpha-2", cwd: "/tmp/alpha", updatedAt: "2026-12-02T10:00:00Z" },
    ],
    [{ sessionId: "beta-1", cwd: "/tmp/beta", title: "Second page" }],
  ],
});
write("turn", {
  turn: [
    {
      update: {
        sessionUpdate: "agent_thought_chunk",
        content: { type: "text", text: "Thinking." },
      },
    },
    { update: text("Hello ") },
    { delayMs: 20 },
    { update: text("from the fake agent.") },
    {
      update: toolCall("t-2", "edit", "Edit /tmp/alpha/one.txt", {
        content: [{ type: "diff", path: "/tmp/alpha/one.txt", oldText: "one", newText: "two" }],
      }),
    },
    {
      request: {
        method: "session/request_permission",
        params: {
          toolCall: { toolCallId: "t-2", title: "Edit /tmp/alpha/one.txt", kind: "edit" },
          options: [
            { optionId: "yes", name: "Allow once", kind: "allow_once" },
            { optionId: "always", name: "Allow always", kind: "allow_always" },
            { optionId: "no", name: "Deny", kind: "reject_once" },
          ],
        },
      },
    },
    { update: done("t-2", "edited") },
    {
      update: {
        sessionUpdate: "plan",
        entries: [{ content: "Edit one.txt", priority: "high", status: "completed" }],
      },
    },
    {
      update: {
        sessionUpdate: "usage_update",
        used: 1200,
        size: 200000,
        cost: { amount: 0.01, currency: "USD" },
      },
    },
    {
      raw: '{"jsonrpc":"2.0","method":"session/update","params":{"sessionId":"s-1","update":{"sessionUpdate":"fake_unknown_kind"}}}\n',
    },
  ],
});
write("stop-reason", { stopReason: "max_tokens" });
write("ignore-cancel", {
  ignoreCancel: true,
  turn: [{ update: text("Working") }, { delayMs: 60000 }],
});
write("requests", {
  requests: [
    { method: "fs/read_text_file", params: { sessionId: "s-1", path: "/tmp/alpha/one.txt" } },
    { method: "fake/unknown_method", params: {} },
  ],
});
write("raw", {
  raw: [
    "\xff\xfe not UTF-8\n",
    "[1,2,3]\n",
    '{"jsonrpc":"2.0","id":"never-sent","result":{}}\n',
    '{"jsonrpc":"2.0","method":"session/upd',
    'ate","params":{"sessionId":"s-1","update":{"sessionUpdate":"agent_message_chunk","content":{"type":"text","text":"split"}}}}\r\n',
  ],
});
write("flood", { flood: { count: 20000, update: text("x"), when: "prompt" } });
write("flood-start", { flood: { count: 20000, update: text("x"), when: "start" } });
write("stderr", { stderr: 300000 });
write("child", { child: true, log: "fake-agent.log" });
write("child-new-group", { child: "newGroup", log: "fake-agent.log" });
write("exit-on", { exitOn: "session/new" });
write("no-read", { noRead: true });
write("ignore-eof", { ignoreEof: true });
write("ignore-term", { ignoreTerm: true, ignoreEof: true });
write("delay", { delayMs: { initialize: 200, "session/new": 300 } });
write("errors", { errors: { "session/new": { code: -32603, message: "Fake failure" } } });
write("log", { log: "fake-agent.log" });
write("log-env", { log: "fake-agent.log", logEnv: true });
