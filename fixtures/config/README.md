# Agent configuration fixtures

Synthetic files for Plan 8's tests, made by `make-fixtures.mjs` (its source is copied below and
lives beside this file; `node fixtures/config/make-fixtures.mjs` writes every file again) and read
once by `check-fixtures.mjs`. Nothing here comes from a real session, account or configuration:
the hook inputs keep the field names and value types the installed agent sent in P8-S1's E5, and
the provenance answers keep the shape its library's `resolveSettings` gave in E3, with every value
and path invented (`alpha`, `beta-project`, `echo sample`, `FAKE_TOKEN_…`, the session id
`00000000-0000-4000-8000-000000000000`, the scratch folder `/tmp/hook-run-0000000000000000`).
Every lane reads these files and never edits them.

| Path | What it is |
| --- | --- |
| `hook-inputs/<Event>.json` | one standard input per event the probe fired: `SessionStart`, `InstructionsLoaded`, `UserPromptSubmit`, `UserPromptExpansion`, `PreToolUse`, `PermissionRequest`, `PostToolUse`, `PostToolUseFailure`, `PostToolBatch`, `MessageDisplay`, `SubagentStart`, `SubagentStop`, `Stop`, `PreCompact`, `PostCompact`, `SessionEnd` |
| `settings/indent-two.json`, `indent-four.json`, `indent-tab.json` | one sample with two spaces, four spaces and tabs |
| `settings/crlf.json`, `bom.json`, `no-final-newline.json` | the same with CRLF line ends, a byte order mark, no final line end |
| `settings/duplicate-key.json` | `model` set twice (the agent takes the second) |
| `settings/unparsable.json`, `unknown-key.json`, `wrong-type.json` | a file that does not parse, one with an unknown top-level key (the agent ignores the key), one with `model` a number (the agent ignores the whole file) |
| `settings/hooks-each-type.json` | hooks of each type the installed agent has: `command` (with `timeout`, with `args`, with `shell`), `prompt`, `agent`, `http`, `mcp_tool` |
| `settings/code-keys.json` | code and guard keys: `apiKeyHelper`, `awsAuthRefresh`, `statusLine`, loader variables, `enabledPlugins`, `acceptEdits`, an allow rule, `disableAllHooks` |
| `settings/secrets.json` | secret-looking names and values made up for the test |
| `settings/deep-64.json` | nesting 64 levels deep |
| `provenance/levels.json` | the library's answer for user, project and local files (E2's layout) |
| `provenance/managed.json` | the same with a managed file (Linux container): `sources` ends with `managed`, which has no `path` and names `policyOrigin` |
| `provenance/subfolder.json` | a session folder below the project: the library reads the user level only |
| `provenance/wrong-type-dropped.json` | a project file with `model` a number: the library leaves the file out |
| `front-matter/agent.md`, `agent-no-name.md`, `agent-no-description.md` | an agent with every field the forms meet; two the agent does not list (it needs `name` and `description`) |
| `front-matter/command.md`, `command-plain.md` | a command with front matter and a `!` line; one without front matter |
| `front-matter/skill.md`, `output-style.md` | a skill with `allowed-tools`, `hooks` and a `!` line; an output style |
| `front-matter/crlf.md`, `bom.md`, `unterminated.md` | CRLF line ends, a byte order mark, a fence never closed |

`biome.json` and `front-matter/.markdownlint.jsonc` keep the formatters off the samples, whose
shapes are the point, and `.gitattributes` keeps their bytes (CRLF included).

## Plan 8b's fixtures

Made by `make-fixtures-8b.mjs` from literals (`node fixtures/config/make-fixtures-8b.mjs --git`
also writes git's output for the diff pairs, with Plan 8's previews' arguments and no user or
system git configuration) and read once by `check-fixtures-8b.mjs`. The facts each keeps are
P8-S2's (`docs/spikes/s11-config-follow-up-probe.md`); every value, name and path is invented
(`/home/someone`, `beta-project`, `sample-market`, `FAKE_TOKEN_…`, the session id
`00000000-0000-4000-8000-000000000000`).

| Path | What it is |
| --- | --- |
| `diff/<case>.old`, `.new`, `.git` | 16 pairs (17 headers) and `git diff --no-index`'s output for each (E2): JSON settings, Markdown headings and prose, a context line starting with `_`, `$`, a digit, a space, a tab or a non-ASCII letter, one over 80 bytes (ASCII and UTF-8), trailing whitespace, CRLF, a change on the first line, a letter line inside the hunk's context, two hunks, no candidate line; git 2.54.0 and 2.39.5 print the same headers (the `index` line's hash length differs, so tests compare the `@@` lines) |
| `plugins/<plugin>/**` | plugin folders of each layout (E3): default folders (`p-user`), a manifest naming other folders and a wrapped inline `hooks` object (`p-proj`), names a level has too (`p-local`), disabled (`p-off`), a path leaving the folder (`p-escape`, which the agent refuses to install), a bare inline event map (`p-inline`), a hooks path beside `hooks/hooks.json` (`p-hookpath`), no manifest (`p-noman`) |
| `plugins/listing-folder.json`, `listing-everywhere.json` | `plugin list --json` as the agent printed it with the project folder and with an empty scratch folder as `cwd`, the paths made synthetic |
| `plugins/loaded.json` | what a session in the folder was offered (`<plugin>:<name>`), which hooks ran, and what was not loaded and why |
| `imports/tree/{config,home-folder,project,outside}/**` | an instruction tree (E4); `{root}` in a file stands for where a test copies `tree/`, which holds the config folder, the home folder and the project |
| `imports/expected.json` | which files of the tree the agent loaded for a headless session in `project/`, and why the others were not |
| `history/<case>.json` | `tool-call`, `tool-failure`, `subagent`, `plain` (E6): `history`, the entries `AgentHost::history` keeps up to that turn (`{ seq, event }`), and `inputs`, the hook inputs the agent gave in that turn |
| `others/<agent>/{home,project,system}/**` | a made-up file of every name each agent documents, in its notation, and its sign-in files, which are never listed (E8); `system/` holds both the macOS folder name and the others' |

`diff/`, `plugins/`, `imports/`, `history/` and `others/` keep their exact bytes (`biome.json`,
and a `.markdownlint.jsonc` in the folders that hold Markdown samples).

## `make-fixtures.mjs`

```js
// Writes every file under fixtures/config/ from literals: the hook inputs keep the fields and value
// types the installed agent sent (P8-S1 E5) with invented values; the provenance answers keep the
// shape the library's resolveSettings gave (E3) with the paths made synthetic.
import { mkdirSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

const root = dirname(fileURLToPath(import.meta.url));
const put = (path, text) => {
  mkdirSync(dirname(join(root, path)), { recursive: true });
  writeFileSync(join(root, path), text);
};
const json = (value) => `${JSON.stringify(value, null, 2)}\n`;

// Hook inputs, one per event the probe fired.
const SID = "00000000-0000-4000-8000-000000000000";
const RUN = "/tmp/hook-run-0000000000000000";
const base = (event) => ({
  session_id: SID,
  transcript_path: `${RUN}/transcript.jsonl`,
  cwd: RUN,
  hook_event_name: event,
});
const turn = { prompt_id: "00000000-0000-4000-8000-000000000001" };
const state = {
  permission_mode: "default",
  effort: { level: "medium" },
  model: "sample-model",
  context_window: { context_window_size: 200000 },
};
const bash = {
  tool_name: "Bash",
  tool_input: { command: "echo sample", description: "Run echo sample" },
};
const result = {
  stdout: "sample",
  stderr: "",
  interrupted: false,
  isImage: false,
  noOutputExpected: false,
};
const toolId = { tool_use_id: "toolu_sample_0001" };
const inputs = {
  SessionStart: {
    ...base("SessionStart"),
    source: "startup",
    seconds_since_last_response: 0,
    context_tokens: 0,
    prompt_cache_likely_expired: false,
    estimated_cache_write_usd: 0,
    ...turn,
    model: "sample-model",
  },
  InstructionsLoaded: {
    ...base("InstructionsLoaded"),
    file_path: `${RUN}/CLAUDE.md`,
    memory_type: "Project",
    load_reason: "session_start",
  },
  UserPromptSubmit: {
    ...base("UserPromptSubmit"),
    ...turn,
    permission_mode: "default",
    prompt: "echo sample",
  },
  UserPromptExpansion: {
    ...base("UserPromptExpansion"),
    ...turn,
    permission_mode: "default",
    expansion_type: "slash_command",
    command_name: "sample-cmd",
    command_args: "",
    command_source: "projectSettings",
    prompt: "/sample-cmd",
  },
  PreToolUse: { ...base("PreToolUse"), ...turn, ...state, ...bash, ...toolId },
  PermissionRequest: {
    ...base("PermissionRequest"),
    ...turn,
    ...state,
    tool_name: "Bash",
    tool_input: { command: "echo sample", description: "Run echo sample" },
    permission_suggestions: [
      {
        type: "addRules",
        rules: [{ toolName: "Bash", ruleContent: "echo sample" }],
        behavior: "allow",
        destination: "localSettings",
      },
    ],
  },
  PostToolUse: {
    ...base("PostToolUse"),
    ...turn,
    ...state,
    ...bash,
    tool_response: result,
    ...toolId,
    duration_ms: 12,
  },
  PostToolUseFailure: {
    ...base("PostToolUseFailure"),
    ...turn,
    ...state,
    tool_name: "Bash",
    tool_input: { command: "exit 3", description: "Run exit 3" },
    ...toolId,
    error: "Exit code 3",
    is_interrupt: false,
    duration_ms: 12,
  },
  PostToolBatch: {
    ...base("PostToolBatch"),
    ...turn,
    ...state,
    tool_calls: [{ ...bash, ...toolId, tool_response: result }],
  },
  MessageDisplay: {
    ...base("MessageDisplay"),
    ...turn,
    turn_id: "00000000-0000-4000-8000-000000000002",
    message_id: "msg_sample_0001",
    index: 0,
    final: true,
    delta: "sample",
  },
  SubagentStart: {
    ...base("SubagentStart"),
    ...turn,
    agent_id: "a0000000000000001",
    agent_type: "general-purpose",
  },
  SubagentStop: {
    ...base("SubagentStop"),
    ...turn,
    permission_mode: "default",
    agent_id: "a0000000000000001",
    agent_type: "general-purpose",
    effort: { level: "medium" },
    model: "sample-model",
    context_window: { context_window_size: 200000 },
    stop_hook_active: false,
    agent_transcript_path: `${RUN}/subagents/agent-a0000000000000001.jsonl`,
    last_assistant_message: "sample",
    background_tasks: [],
    session_crons: [],
  },
  Stop: {
    ...base("Stop"),
    ...turn,
    ...state,
    stop_hook_active: false,
    last_assistant_message: "sample",
    background_tasks: [],
    session_crons: [],
  },
  PreCompact: { ...base("PreCompact"), ...turn, trigger: "manual", custom_instructions: null },
  PostCompact: {
    ...base("PostCompact"),
    ...turn,
    trigger: "manual",
    compact_summary: "Sample summary.",
  },
  SessionEnd: { ...base("SessionEnd"), ...turn, reason: "other" },
};
for (const [event, value] of Object.entries(inputs)) put(`hook-inputs/${event}.json`, json(value));

// Settings files of every shape the checks meet.
const sample = {
  model: "sample-model",
  permissions: { allow: ["Bash(echo sample)"], deny: ["Read(./secrets/**)"] },
  env: { SAMPLE_VAR: "sample" },
};
put("settings/indent-two.json", `${JSON.stringify(sample, null, 2)}\n`);
put("settings/indent-four.json", `${JSON.stringify(sample, null, 4)}\n`);
put("settings/indent-tab.json", `${JSON.stringify(sample, null, "\t")}\n`);
put("settings/crlf.json", `${JSON.stringify(sample, null, 2).replace(/\n/g, "\r\n")}\r\n`);
put("settings/bom.json", `\uFEFF${JSON.stringify(sample, null, 2)}\n`);
put("settings/no-final-newline.json", JSON.stringify(sample, null, 2));
put(
  "settings/duplicate-key.json",
  '{\n  "model": "sample-first",\n  "model": "sample-second"\n}\n',
);
put("settings/unparsable.json", '{\n  "model": "sample-model",\n}}\n');
put("settings/unknown-key.json", '{\n  "model": "sample-model",\n  "sampleUnknownKey": 1\n}\n');
put("settings/wrong-type.json", '{\n  "model": 5\n}\n');
put(
  "settings/hooks-each-type.json",
  json({
    hooks: {
      PreToolUse: [
        {
          matcher: "Bash",
          hooks: [
            { type: "command", command: "echo sample", timeout: 30 },
            { type: "command", command: "echo", args: ["sample"] },
            { type: "command", command: "echo sample", shell: "powershell" },
          ],
        },
      ],
      UserPromptSubmit: [{ hooks: [{ type: "prompt", prompt: "Say sample." }] }],
      Stop: [{ hooks: [{ type: "agent", prompt: "Check sample." }] }],
      PostToolUse: [{ matcher: "*", hooks: [{ type: "http", url: "http://127.0.0.1:9/sample" }] }],
      SessionStart: [
        {
          matcher: "startup",
          hooks: [{ type: "mcp_tool", server: "sample-server", tool: "sample_tool" }],
        },
      ],
    },
  }),
);
put(
  "settings/code-keys.json",
  json({
    apiKeyHelper: "echo FAKE_TOKEN_sample",
    awsAuthRefresh: "echo sample",
    statusLine: { type: "command", command: "echo sample", padding: 0 },
    env: { NODE_OPTIONS: "--sample", CLAUDE_CODE_SHELL_PREFIX: "echo" },
    enabledPlugins: { "sample-plugin@sample-market": true },
    permissions: { defaultMode: "acceptEdits", allow: ["Bash(echo sample:*)"] },
    disableAllHooks: true,
  }),
);
put(
  "settings/secrets.json",
  json({
    env: {
      SAMPLE_API_KEY: "FAKE_TOKEN_0000000000000000",
      SAMPLE_URL: "https://sample:FAKE_TOKEN_0000@127.0.0.1/",
      SAMPLE_HEADER: "Bearer FAKE_TOKEN_0000000000000000",
      SAMPLE_PLAIN: "sample",
    },
  }),
);
let deep = '{"leaf": "sample"}';
for (let i = 0; i < 63; i++) deep = `{"k${i}": ${deep}}`;
put("settings/deep-64.json", `${deep}\n`);

// The library's answers (resolveSettings with the user, project and local sources).
const U = "/home/someone/.claude/settings.json";
const P = "/home/someone/beta-project/.claude/settings.json";
const L = "/home/someone/beta-project/.claude/settings.local.json";
const userS = {
  env: { SAMPLE_VAR: "u" },
  permissions: { allow: ["Bash(echo sample)"] },
  model: "m-user",
  hooks: { Stop: [{ hooks: [{ type: "command", command: "echo sample" }] }] },
};
const projectS = {
  permissions: { deny: ["Bash(echo sample)"], defaultMode: "acceptEdits" },
  model: "m-project",
  outputStyle: "sample-style",
};
const localS = { env: { SAMPLE_VAR: "l", ANTHROPIC_MODEL: "m-env-local" }, disableAllHooks: false };
put(
  "provenance/levels.json",
  json({
    effective: {
      env: { SAMPLE_VAR: "l", ANTHROPIC_MODEL: "m-env-local" },
      permissions: {
        allow: ["Bash(echo sample)"],
        deny: ["Bash(echo sample)"],
        defaultMode: "acceptEdits",
      },
      model: "m-project",
      hooks: userS.hooks,
      outputStyle: "sample-style",
      disableAllHooks: false,
    },
    provenance: {
      env: { source: "local", path: L },
      permissions: { source: "project", path: P },
      model: { source: "project", path: P },
      hooks: { source: "user", path: U },
      outputStyle: { source: "project", path: P },
      disableAllHooks: { source: "local", path: L },
    },
    sources: [
      { source: "user", settings: userS, path: U },
      { source: "project", settings: projectS, path: P },
      { source: "local", settings: localS, path: L },
    ],
    machinePolicy: { didNotLoad: false },
  }),
);
put(
  "provenance/managed.json",
  json({
    effective: {
      env: { SAMPLE_VAR: "l" },
      permissions: {
        allow: ["Bash(echo sample)"],
        deny: ["Bash(echo sample)", "Read(./secrets/**)"],
      },
      model: "m-managed",
    },
    provenance: {
      env: { source: "local", path: L },
      permissions: { source: "managed", policyOrigin: "file" },
      model: { source: "managed", policyOrigin: "file" },
    },
    sources: [
      {
        source: "user",
        settings: {
          env: { SAMPLE_VAR: "u" },
          permissions: { allow: ["Bash(echo sample)"] },
          model: "m-user",
        },
        path: U,
      },
      {
        source: "project",
        settings: { permissions: { deny: ["Bash(echo sample)"] }, model: "m-project" },
        path: P,
      },
      { source: "local", settings: { env: { SAMPLE_VAR: "l" } }, path: L },
      {
        source: "managed",
        settings: { permissions: { deny: ["Read(./secrets/**)"] }, model: "m-managed" },
        policyOrigin: "file",
      },
    ],
    machinePolicy: { didNotLoad: false },
  }),
);
put(
  "provenance/subfolder.json",
  json({
    effective: { model: "m-user" },
    provenance: { model: { source: "user", path: U } },
    sources: [{ source: "user", settings: { model: "m-user" }, path: U }],
    machinePolicy: { didNotLoad: false },
  }),
);
put(
  "provenance/wrong-type-dropped.json",
  json({
    effective: { model: "m-user" },
    provenance: { model: { source: "user", path: U } },
    sources: [{ source: "user", settings: { model: "m-user" }, path: U }],
    machinePolicy: { didNotLoad: false },
  }),
);

// Front matter of each kind.
put(
  "front-matter/agent.md",
  "---\nname: sample-reviewer\ndescription: Reviews sample changes\ntools: Read, Bash\nmodel: sample-model\npermissionMode: plan\nhooks:\n  PreToolUse:\n    - matcher: Bash\n      hooks:\n        - type: command\n          command: echo sample\n---\nBody of the sample agent.\n",
);
put("front-matter/agent-no-name.md", "---\ndescription: Listed only with a name\n---\nBody.\n");
put("front-matter/agent-no-description.md", "---\nname: sample-silent\n---\nBody.\n");
put(
  "front-matter/command.md",
  "---\ndescription: Says sample\nargument-hint: [word]\nallowed-tools: Bash(echo sample)\nmodel: sample-model\n---\nRun: !`echo sample`\n",
);
put("front-matter/command-plain.md", "Say sample.\n");
put(
  "front-matter/skill.md",
  "---\nname: sample-skill\ndescription: Does a sample thing\nallowed-tools: Bash(echo sample)\nhooks:\n  Stop:\n    - hooks:\n        - type: command\n          command: echo sample\n---\nRun: !`echo sample`\n",
);
put(
  "front-matter/output-style.md",
  "---\nname: sample-style\ndescription: Writes as a sample\nkeep-coding-instructions: true\n---\nWrite as a sample.\n",
);
put(
  "front-matter/crlf.md",
  "---\r\nname: sample-crlf\r\ndescription: CRLF line ends\r\n---\r\nBody.\r\n",
);
put(
  "front-matter/bom.md",
  "\uFEFF---\nname: sample-bom\ndescription: Starts with a BOM\n---\nBody.\n",
);
put("front-matter/unterminated.md", "---\nname: sample-open\ndescription: Never closed\nBody.\n");
```

## `check-fixtures.mjs`

```js
// Reads every fixture once: the JSON ones parse (except the two that must not), and each
// front matter sample opens with its fence.
import { readdirSync, readFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

const root = dirname(fileURLToPath(import.meta.url));
const broken = new Set(["settings/unparsable.json"]);
let count = 0;
for (const folder of ["hook-inputs", "settings", "provenance"]) {
  for (const name of readdirSync(join(root, folder))) {
    const path = `${folder}/${name}`;
    const text = readFileSync(join(root, path), "utf8").replace(/^\uFEFF/, "");
    let ok = true;
    try {
      JSON.parse(text);
    } catch {
      ok = false;
    }
    if (ok === broken.has(path)) throw new Error(`${path}: parse ${ok ? "passed" : "failed"}`);
    count++;
  }
}
for (const name of readdirSync(join(root, "front-matter")).filter((n) => n.endsWith(".md"))) {
  const text = readFileSync(join(root, "front-matter", name), "utf8").replace(/^\uFEFF/, "");
  if (name !== "command-plain.md" && !text.startsWith("---")) throw new Error(`${name}: no fence`);
  count++;
}
console.log(`${count} fixtures read`);
```
