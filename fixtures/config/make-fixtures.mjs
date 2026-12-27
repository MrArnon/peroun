// Writes every file under fixtures/config/ from literals: the hook inputs keep the fields and value
// types as the installed agent sent them in the probe, with invented values; the provenance answers
// keep the shape the library's resolveSettings gave in the probe, with the paths made synthetic.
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
