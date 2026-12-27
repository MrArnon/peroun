# Protocol agent fixtures

Synthetic files for Plan 6's tests, made by the script below (its source is copied here and lives
beside this file). Nothing here comes from a real agent, session or account: ids, titles, folders
and texts are invented (`alpha`, `beta-agent`, `/tmp/alpha`). Every lane reads these files and
never edits them.

| Path | What it is | Made by |
| --- | --- | --- |
| `fake-agent.mjs <scenario.json>` | the scripted protocol agent (below) | by hand |
| `make-scenarios.mjs` | writes `scenarios/` | by hand |
| `scenarios/initialize.json` | `initialize`: an agent named `beta-agent` 9.9.9 that neither loads sessions nor takes images | `make-scenarios.mjs` |
| `scenarios/session.json` | `session`: the id `alpha-1`, two modes, a `select` option of category `model` and a `boolean` option, and the unstable `models` | `make-scenarios.mjs` |
| `scenarios/auth-required.json` | `authRequired` with one method, `fake-login` | `make-scenarios.mjs` |
| `scenarios/history.json` | `history`: a user chunk, two agent chunks, a read tool call and its result | `make-scenarios.mjs` |
| `scenarios/sessions.json` | `sessions`: two pages, three sessions, one without a title | `make-scenarios.mjs` |
| `scenarios/turn.json` | `turn`: a thought, text in two chunks with a delay, an edit tool call with a diff, a permission request, the call's result, a plan, usage with a cost, and a raw update of an unknown kind | `make-scenarios.mjs` |
| `scenarios/stop-reason.json` | `stopReason` `max_tokens` | `make-scenarios.mjs` |
| `scenarios/ignore-cancel.json` | `ignoreCancel` with a turn that waits 60 s | `make-scenarios.mjs` |
| `scenarios/requests.json` | `requests`: `fs/read_text_file` and an unknown method | `make-scenarios.mjs` |
| `scenarios/raw.json` | `raw`: invalid UTF-8, a JSON array, a response with an unknown id, and a message split in two writes ending in CRLF | `make-scenarios.mjs` |
| `scenarios/flood.json`, `scenarios/flood-start.json` | `flood`: 20,000 agent chunks inside the next prompt, or right after `initialize` | `make-scenarios.mjs` |
| `scenarios/stderr.json` | `stderr`: 300,000 bytes, more than the 262,144 B ring | `make-scenarios.mjs` |
| `scenarios/child.json`, `scenarios/child-new-group.json` | `child` `true` and `"newGroup"`, with `log` | `make-scenarios.mjs` |
| `scenarios/exit-on.json` | `exitOn` `session/new` | `make-scenarios.mjs` |
| `scenarios/no-read.json` | `noRead` | `make-scenarios.mjs` |
| `scenarios/ignore-eof.json` | `ignoreEof` | `make-scenarios.mjs` |
| `scenarios/ignore-term.json` | `ignoreTerm` with `ignoreEof` | `make-scenarios.mjs` |
| `scenarios/delay.json` | `delayMs`: 200 ms before `initialize`'s answer, 300 ms before `session/new`'s | `make-scenarios.mjs` |
| `scenarios/errors.json` | `errors`: `session/new` answers `-32603` "Fake failure" | `make-scenarios.mjs` |
| `scenarios/log.json`, `scenarios/log-env.json` | `log` (and `logEnv`) to `fake-agent.log` | `make-scenarios.mjs` |

Run `node fixtures/acp/make-scenarios.mjs` to write `scenarios/` again; the output is
byte-for-byte the committed files. A test that needs other values (an 8 MiB line, a long replay, a
path of its own for `log`) writes its own scenario file into a temporary folder.

## The fake agent

`node fake-agent.mjs <scenario.json>` speaks the protocol on standard input and output, one JSON
message a line, with no dependencies. A relative `log` path is resolved against its working
folder. Every scenario key is optional:

| Key | Effect |
| --- | --- |
| `initialize` | the result it answers (default: `protocolVersion: 1`, `loadSession: true`, prompt images, `sessionCapabilities` `list`, `resume` and `close`, no sign-in methods, `agentInfo` `fake-agent` 0.0.1) |
| `session` | the result of `session/new`, and without its `sessionId` of `load` and `resume` (default: a session id `s-1`, no modes or options); may hold `modes`, `configOptions` and the unstable `models`; `session/set_config_option` answers its `configOptions` |
| `authRequired` | `true`: `session/new`, `load` and `resume` fail with `-32000` "Authentication required" until `authenticate` with a listed method id succeeds; an unlisted id answers `-32602` |
| `history` | the updates it replays on `session/load` before answering |
| `sessions` | the pages it answers to `session/list`, each a list; the cursor between them is the next page's index as a string |
| `turn` | the steps it runs on `session/prompt`, in order: `{ "update": … }` (a `session/update`), `{ "request": { "method", "params" } }` (a request to the client with the session id added to its params; it waits for the answer, which it logs), `{ "delayMs": n }`, `{ "raw": "…" }` (bytes as they are) |
| `stopReason` | the prompt's answer (default `end_turn`); a cancelled turn answers `cancelled` |
| `ignoreCancel` | `true`: never answers a prompt after `session/cancel` |
| `requests` | requests it sends to the client after `initialize` (ids `fake-<n>`); their answers are logged |
| `raw` | strings it writes after `initialize`, 10 ms apart so each arrives as its own read; each character U+0000 to U+00FF is one byte |
| `flood` | `{ "count": n, "update": …, "when": "start" \| "prompt" }`: repeats an update n times as fast as it can, right after `initialize` (`start`) or inside the next `session/prompt` before its answer (`prompt`, the default) |
| `stderr` | a number of bytes of error output it writes at start |
| `child` | `true`: starts a child that sleeps 600 s and logs `{"child": <pid>}`; `"newGroup"`: the child leads a group of its own (Unix) |
| `exitOn` | a method after whose answer it exits with code 3 |
| `noRead` | `true`: after `initialize` it stops reading its input, so the client's writes back up |
| `ignoreEof` | `true`: it keeps running after its input closes |
| `ignoreTerm` | `true`: it ignores `SIGTERM` |
| `delayMs` | an object from a method name to a delay before answering |
| `errors` | an object from a method name to the JSON-RPC error it answers instead |
| `log` | a path where it appends `{"received": <message>}` for every message it receives (answers to its own requests included) |
| `logEnv` | `true`: its first `log` line is `{"env": …}`, the environment it was started with |

Methods it does not know answer `-32601` "Method not found"; `session/close`, `set_mode` and
`set_model` answer `{}`.

## `make-scenarios.mjs`

```js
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
```
