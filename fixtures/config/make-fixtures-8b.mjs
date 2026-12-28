// Writes Plan 8b's fixtures under fixtures/config/{diff,plugins,imports,history,others}/ from
// literals. With --git it also runs `git diff --no-index` on each diff pair, with the arguments
// Plan 8's previews pass and no user or system git configuration, into diff/<case>.git.
import { execFileSync } from "node:child_process";
import { mkdirSync, mkdtempSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

const root = dirname(fileURLToPath(import.meta.url));
const put = (path, text) => {
  mkdirSync(dirname(join(root, path)), { recursive: true });
  writeFileSync(join(root, path), text);
};
const json = (value) => `${JSON.stringify(value, null, 2)}\n`;
const lines = (...l) => `${l.join("\n")}\n`;

// Diff pairs: each changes a line a few lines below the candidate context line.
const pad = (n) => Array.from({ length: n }, (_, i) => `  filler ${i + 1}`);
const pair = (before, rest = 6) => {
  const old = [...before, ...pad(rest), "  sample old", ...pad(4)];
  return [lines(...old), lines(...old.map((l) => (l === "  sample old" ? "  sample new" : l)))];
};
const long = `alpha${"-sample".repeat(14)}`;
const longUtf8 = `beta ${"\u00e9".repeat(50)}`;
const diffs = {
  "json-settings": [
    json({
      model: "sample-model",
      permissions: {
        allow: ["Bash(echo a)", "Bash(echo b)"],
        deny: ["Read(./secrets/**)"],
        defaultMode: "default",
      },
      env: { SAMPLE_VAR: "a" },
    }),
    json({
      model: "sample-model",
      permissions: {
        allow: ["Bash(echo a)", "Bash(echo b)"],
        deny: ["Read(./secrets/**)"],
        defaultMode: "plan",
      },
      env: { SAMPLE_VAR: "a" },
    }),
  ],
  "markdown-headings": [
    lines(
      "# Sample title",
      "",
      "Intro prose line.",
      "",
      "## Section two",
      "",
      "- item one",
      "- item two",
      "- item three",
      "- item four",
      "",
      "Old closing words.",
      "",
    ),
    lines(
      "# Sample title",
      "",
      "Intro prose line.",
      "",
      "## Section two",
      "",
      "- item one",
      "- item two",
      "- item three",
      "- item four",
      "",
      "New closing words.",
      "",
    ),
  ],
  underscore: pair(["_sample_private = 1"]),
  dollar: pair(["$sample = 1"]),
  digit: pair(["letter line first", "1 starts with a digit"]),
  "leading-space": pair(["letter line first", " starts with a space"]),
  "leading-tab": pair(["letter line first", "\tstarts with a tab"]),
  "non-ascii-letter": pair(["letter line first", "\u00c4rger starts with a non-ASCII letter"]),
  "long-context": pair([long]),
  "long-context-utf8": pair([longUtf8]),
  "trailing-whitespace": pair(["sample context  \t "]),
  "crlf-context": [
    "sample crlf context\r\n  a\r\n  b\r\n  c\r\n  d\r\n  old\r\n  e\r\n",
    "sample crlf context\r\n  a\r\n  b\r\n  c\r\n  d\r\n  new\r\n  e\r\n",
  ],
  "first-line": [lines("old first", "second", "third"), lines("new first", "second", "third")],
  "inside-context": [
    lines("outer letter line", "  x", "inner letter line", "  y", "  z", "  old", "  w"),
    lines("outer letter line", "  x", "inner letter line", "  y", "  z", "  new", "  w"),
  ],
  "two-hunks": (() => {
    const old = [
      "first context",
      ...pad(5),
      "  change one old",
      ...pad(10),
      "second context",
      ...pad(5),
      "  change two old",
      ...pad(3),
    ];
    const neu = old.map((l) => l.replace("one old", "one new").replace("two old", "two new"));
    return [lines(...old), lines(...neu)];
  })(),
  "no-context-line": pair(["  only indented lines", "{"]),
};
for (const [name, [old, neu]] of Object.entries(diffs)) {
  put(`diff/${name}.old`, old);
  put(`diff/${name}.new`, neu);
}
if (process.argv.includes("--git")) {
  const home = mkdtempSync(join(tmpdir(), "peroun-p8b-git-"));
  const env = {
    PATH: process.env.PATH,
    HOME: home,
    GIT_CONFIG_NOSYSTEM: "1",
    GIT_CONFIG_GLOBAL: "/dev/null",
    LC_ALL: "C",
  };
  for (const name of Object.keys(diffs)) {
    const args = [
      "-c",
      "core.autocrlf=false",
      "-c",
      "core.attributesFile=",
      "diff",
      "--no-index",
      "--no-color",
      "--no-ext-diff",
      "--no-textconv",
      "-U3",
      "--",
      `${name}.old`,
      `${name}.new`,
    ];
    let out;
    try {
      out = execFileSync("git", args, { cwd: join(root, "diff"), env });
    } catch (e) {
      if (e.status !== 1) throw e;
      out = e.stdout;
    }
    writeFileSync(join(root, "diff", `${name}.git`), out);
  }
  rmSync(home, { recursive: true });
}

// Plugins: folders of each layout, as the installed agent took them (P8-S2 E3), and its listing
// with the paths made synthetic.
const CFG = "/home/someone/.claude";
const PROJ = "/home/someone/beta-project";
const md = (name, desc) => `---\nname: ${name}\ndescription: ${desc}\n---\nBody.\n`;
const cmd = (desc) => `---\ndescription: ${desc}\n---\nSay sample.\n`;
const hookOf = (tag) => ({
  UserPromptSubmit: [
    { hooks: [{ type: "command", command: `echo ${tag} "\${CLAUDE_PLUGIN_ROOT}"` }] },
  ],
});
const man = (name, extra = {}) =>
  json({ name, version: "0.0.1", description: `Sample ${name}`, ...extra });
const plugin = (name, files) => {
  for (const [path, text] of Object.entries(files)) put(`plugins/${name}/${path}`, text);
};
plugin("p-user", {
  ".claude-plugin/plugin.json": man("p-user"),
  "agents/pu-agent.md": md("pu-agent", "Sample plugin agent"),
  "commands/pu-cmd.md": cmd("Sample plugin command"),
  "commands/nested/pu-deep.md": cmd("Sample nested command"),
  "skills/pu-skill/SKILL.md": md("pu-skill", "Sample plugin skill"),
  "hooks/hooks.json": json({ hooks: hookOf("sample-user") }),
  "CLAUDE.md": "Sample text the agent does not read.\n",
});
plugin("p-proj", {
  ".claude-plugin/plugin.json": man("p-proj", {
    commands: "./extra-cmds/",
    agents: ["./extra-agents/pp-agent.md"],
    skills: "./extra-skills/",
    hooks: { hooks: hookOf("sample-wrapped") },
  }),
  "extra-cmds/pp-cmd.md": cmd("Sample named command"),
  "extra-agents/pp-agent.md": md("pp-agent", "Sample named agent"),
  "extra-skills/pp-skill/SKILL.md": md("pp-skill", "Sample named skill"),
  "commands/pp-default-cmd.md": cmd("Sample default command the agent ignores"),
  "agents/pp-default-agent.md": md("pp-default-agent", "Sample default agent the agent ignores"),
  "hooks/hooks.json": json({ hooks: hookOf("sample-default-file") }),
});
plugin("p-local", {
  ".claude-plugin/plugin.json": man("p-local"),
  "commands/clash-cmd.md": cmd("Sample command named as a level's"),
  "agents/clash-agent.md": md("clash-agent", "Sample agent named as a level's"),
  "skills/clash-skill/SKILL.md": md("clash-skill", "Sample skill named as a level's"),
  "hooks/hooks.json": json({ hooks: hookOf("sample-local") }),
});
plugin("p-off", {
  ".claude-plugin/plugin.json": man("p-off"),
  "commands/po-cmd.md": cmd("Sample command of a disabled plugin"),
  "hooks/hooks.json": json({ hooks: hookOf("sample-off") }),
});
plugin("p-escape", {
  ".claude-plugin/plugin.json": man("p-escape", { commands: "../../outside-cmds/" }),
  "commands/pe-cmd.md": cmd("Sample command"),
});
plugin("p-inline", {
  ".claude-plugin/plugin.json": man("p-inline", { hooks: hookOf("sample-inline") }),
});
plugin("p-hookpath", {
  ".claude-plugin/plugin.json": man("p-hookpath", { hooks: "./extra/hooks.json" }),
  "extra/hooks.json": json({ hooks: hookOf("sample-named-file") }),
  "hooks/hooks.json": json({ hooks: hookOf("sample-default-file") }),
});
plugin("p-noman", {
  "commands/noman-cmd.md": cmd("Sample command of a plugin with no manifest"),
  "hooks/hooks.json": json({ hooks: hookOf("sample-noman") }),
});
const at = "2026-01-01T00:00:00.000Z";
// Field order as printed; folderVersion only where the scope reaches the listing's folder.
const row = (id, scope, enabled, o = {}) => ({
  id: `${id}@sample-market`,
  version: "0.0.1",
  scope,
  enabled,
  installPath: `${CFG}/plugins/cache/sample-market/${id}/0.0.1`,
  readFromFolder: `/home/someone/sample-market/plugins/${id}`,
  ...(o.reaches ? { folderVersion: "0.0.1" } : {}),
  installedAt: at,
  lastUpdated: at,
  ...(o.project ? { projectPath: PROJ } : {}),
  ...(o.notes
    ? {
        notes: ["commands", "agents"].map(
          (c) => `Default ${c}/ folder is ignored because the manifest sets "${c}"`,
        ),
        noteDetails: ["commands", "agents"].map((component) => ({
          type: "folder-shadowed-by-manifest",
          plugin: id,
          component,
          path: `/home/someone/sample-market/plugins/${id}/${component}`,
        })),
      }
    : {}),
  projectEnabled: o.projectEnabled === true,
});
const builtin = {
  id: "cc-plugin-sample@builtin",
  version: "unknown",
  scope: "user",
  enabled: true,
  hasUserConfig: true,
  displayName: "Sample",
  summary: "Sample built-in item",
  category: "model-input",
  defaultEnabled: true,
};
const listing = (f) => [
  row("p-local", "local", f, { reaches: f, project: true }),
  row("p-off", "user", false, { reaches: true }),
  row("p-proj", "project", f, { reaches: f, project: true, notes: f, projectEnabled: f }),
  row("p-user", "user", true, { reaches: true }),
  builtin,
];
put("plugins/listing-folder.json", json(listing(true)));
put("plugins/listing-everywhere.json", json(listing(false)));
// What a session in the folder was offered (the request's listings) and which hooks ran.
put(
  "plugins/loaded.json",
  json({
    offered: {
      agents: ["p-local:clash-agent", "p-proj:pp-agent", "p-user:pu-agent"],
      commands: ["p-user:nested:pu-deep", "p-user:pu-cmd", "p-proj:pp-cmd", "p-local:clash-cmd"],
      skills: ["p-user:pu-skill", "p-proj:pp-skill", "p-local:clash-skill"],
    },
    levelItemsKept: ["clash-agent", "clash-cmd", "clash-skill"],
    hooksRan: [
      "sample-user",
      "sample-default-file",
      "sample-local",
      "sample-inline",
      "sample-named-file",
      "sample-noman",
    ],
    notLoaded: {
      "p-off": "disabled",
      "p-escape": "not installed: the manifest's commands path leaves the plugin folder",
      "p-proj commands/ and agents/": "the manifest names other folders",
      "p-proj inline hooks wrapped in hooks": "not run",
      "p-user CLAUDE.md": "not read",
    },
  }),
);

// Imports: an instruction tree (P8-S2 E4). `{root}` stands for where a test copies `imports/tree`,
// `{home}` for its home folder; expected.json lists what the agent loaded from it.
const T = "imports/tree";
put(
  `${T}/project/CLAUDE.md`,
  lines(
    "Sample root.",
    "@rel/hop1.md",
    "@~/home-import.md",
    "@{root}/project/abs-import.md",
    "Some prose with an inline @prose-import.md in the middle.",
    "Code span `@span-import.md` here.",
    "```",
    "@fenced-import.md",
    "```",
    "@missing-import.md",
    "@../outside/outside-import.md",
    "@cyc-a.md",
    "@notes.txt",
    "@data.json",
    "@noext",
    "@image.png",
    "@sub dir/spaced.md",
    "@sub\\ dir/escaped.md",
  ),
);
for (let i = 1; i <= 7; i++)
  put(`${T}/project/rel/hop${i}.md`, lines(`Hop ${i}.`, i < 7 ? `@hop${i + 1}.md` : ""));
for (const n of ["abs-import", "prose-import", "span-import", "fenced-import"]) {
  put(`${T}/project/${n}.md`, lines(`Sample ${n}.`));
}
put(`${T}/home-folder/home-import.md`, lines("Sample home import."));
put(`${T}/outside/outside-import.md`, lines("Sample outside import.", "@outside-two.md"));
put(`${T}/outside/outside-two.md`, lines("Sample outside two."));
put(`${T}/project/cyc-a.md`, lines("Cycle A.", "@cyc-b.md"));
put(`${T}/project/cyc-b.md`, lines("Cycle B.", "@cyc-a.md"));
put(`${T}/project/notes.txt`, lines("Sample text file."));
put(`${T}/project/data.json`, json({ sample: true }));
put(`${T}/project/noext`, lines("Sample file without an extension."));
put(`${T}/project/image.png`, "\x89PNG\r\n\x1a\n\0\0\0\rIHDRsample");
put(`${T}/project/sub dir/spaced.md`, lines("Sample spaced."));
put(`${T}/project/sub dir/escaped.md`, lines("Sample escaped."));
put(`${T}/project/.claude/rules/r.md`, lines("Sample rule.", "@rule-import.md"));
put(`${T}/project/.claude/rules/rule-import.md`, lines("Sample rule import."));
put(`${T}/project/CLAUDE.local.md`, lines("Sample local.", "@local-import.md"));
put(`${T}/project/local-import.md`, lines("Sample local import."));
put(
  `${T}/config/CLAUDE.md`,
  lines(
    "Sample user.",
    "@user-rel.md",
    "@~/home-user.md",
    "@{root}/outside/outside-user.md",
    "@u1.md",
  ),
);
put(`${T}/config/user-rel.md`, lines("Sample user relative."));
put(`${T}/home-folder/home-user.md`, lines("Sample home import from the user level."));
put(`${T}/outside/outside-user.md`, lines("Sample outside import from the user level."));
for (let i = 1; i <= 6; i++) put(`${T}/config/u${i}.md`, lines(`User hop ${i}.`, `@u${i + 1}.md`));
const S = `${T}/project/.claude/skills/sk`;
put(
  `${S}/SKILL.md`,
  "---\nname: sk\ndescription: Sample skill\n---\nRead reference.md and run scripts/check.sh.\n@reference.md\n",
);
put(`${S}/reference.md`, lines("Sample reference."));
put(`${S}/scripts/check.sh`, "#!/bin/sh\necho sample\n");
put(`${S}/notes/deep/more.md`, lines("Sample deep note."));
put(
  "imports/expected.json",
  json({
    session:
      "a headless session in {root}/project with HOME {root}/home-folder and the config folder {root}/config",
    loaded: [
      "config/CLAUDE.md",
      "config/user-rel.md",
      "home-folder/home-user.md",
      "outside/outside-user.md",
      "config/u1.md",
      "config/u2.md",
      "config/u3.md",
      "config/u4.md",
      "project/CLAUDE.md",
      "project/rel/hop1.md",
      "project/rel/hop2.md",
      "project/rel/hop3.md",
      "project/rel/hop4.md",
      "project/abs-import.md",
      "project/prose-import.md",
      "project/cyc-a.md",
      "project/cyc-b.md",
      "project/notes.txt",
      "project/data.json",
      "project/noext",
      "project/sub dir/escaped.md",
      "project/.claude/rules/r.md",
      "project/.claude/rules/rule-import.md",
      "project/CLAUDE.local.md",
      "project/local-import.md",
    ],
    notLoaded: {
      "project/rel/hop5.md": "five hops from the file that imports the chain",
      "config/u5.md": "five hops",
      "home-folder/home-import.md":
        "outside the project, imported by a project file (a headless run skips it)",
      "outside/outside-import.md": "outside the project, imported by a project file",
      "project/span-import.md": "in a code span",
      "project/fenced-import.md": "in a fenced block",
      "project/missing-import.md": "does not exist; no message",
      "project/image.png": "not text",
      "project/sub dir/spaced.md": "an unescaped space ends the path",
      "project/.claude/skills/sk/reference.md": "imports in SKILL.md are not followed",
    },
    skill: {
      atStart: ["description"],
      whenInvoked: ["SKILL.md body"],
      neverUnasked: ["reference.md", "scripts/check.sh", "notes/deep/more.md"],
    },
  }),
);

// Session histories (P8-S2 E6): what AgentHost::history keeps for a session held open through the
// sidecar (a stream delta dropped once its message lands, one record per task), and the hook inputs
// the agent gave in the same turn. Each case holds the turns up to its own; values are invented.
const SID8 = "00000000-0000-4000-8000-000000000000";
const CWD8 = "/home/someone/beta-project";
const TP = `${CFG}/projects/-home-someone-beta-project/${SID8}.jsonl`;
const MODEL = "sample-model";
const pid = (n) => `00000000-0000-4000-8000-00000000000${n}`;
const msg = (n) => `msg_sample_000${n}`;
const tool = (n) => `toolu_sample_000${n}`;
const ready = {
  kind: "ready",
  agentSessionId: SID8,
  model: MODEL,
  permissionMode: "default",
  cwd: CWD8,
  mcpServers: [],
  slashCommands: ["compact", "clear"],
};
const commands = {
  kind: "commands",
  commands: [{ name: "compact", description: "Sample", argumentHint: "" }],
};
const models = (effort) => ({
  kind: "models",
  models: [
    {
      value: "default",
      displayName: "Default",
      description: "Sample",
      effortLevels: ["low", "medium", "high"],
      resolvedModel: MODEL,
    },
  ],
  current: "default",
  effort,
});
const ctx = (w) => ({ kind: "contextUsage", usedTokens: 11, windowTokens: w });
const status = { kind: "other", type: "system/status" };
const say = (n, text) => ({
  kind: "assistantMessage",
  messageId: msg(n),
  blocks: [{ type: "text", text }],
  nextIndex: 1,
});
const use = (n, t, name, input) => ({
  kind: "assistantMessage",
  messageId: msg(n),
  blocks: [{ type: "toolUse", id: tool(t), name, input }],
  nextIndex: 1,
});
const end = (text) => ({ kind: "turnEnd", isError: false, durationMs: 100, costUsd: 0.0001, text });
const bashIn = (c) => ({ command: c, description: `Run ${c}` });
const agentIn = {
  description: "Sample subagent",
  prompt: "say sample",
  subagent_type: "general-purpose",
  run_in_background: false,
};
const task = {
  taskId: "a0000000000000001",
  status: "completed",
  description: "Sample subagent",
  kind: "subagent",
  subagentType: "general-purpose",
  toolUseId: tool(3),
  backgrounded: false,
  lastToolName: null,
  summary: "ok",
  tokens: 15,
  toolUses: 0,
  durationMs: 32,
};
const turns = [
  {
    name: "tool-call",
    prompt: "run sample",
    events: [
      commands,
      models(null),
      models("medium"),
      ready,
      commands,
      status,
      use(1, 1, "Bash", bashIn("echo sample")),
      ctx(null),
      { kind: "toolResult", toolUseId: tool(1), text: "sample", isError: false },
      status,
      say(2, "ok"),
      ctx(null),
      ctx(1000000),
      end("ok"),
    ],
  },
  {
    name: "tool-failure",
    prompt: "fail sample",
    events: [
      ready,
      status,
      use(3, 2, "Bash", bashIn("exit 3")),
      {
        kind: "permissionRequest",
        requestId: "req-1",
        toolName: "Bash",
        input: bashIn("exit 3"),
        canAllowAlways: true,
        reason: "This command requires approval",
      },
      {
        kind: "responded",
        requestId: "req-1",
        response: { kind: "permission", decision: "allowOnce" },
      },
      { kind: "toolResult", toolUseId: tool(2), text: "Exit code 3", isError: true },
      status,
      say(4, "ok"),
      ctx(1000000),
      end("ok"),
    ],
  },
  {
    name: "subagent",
    prompt: "sub sample",
    events: [
      ready,
      status,
      use(5, 3, "Agent", agentIn),
      ctx(1000000),
      { kind: "task", task },
      {
        kind: "toolResult",
        toolUseId: tool(3),
        text: "[Subagent hand-back] The report follows:\n  ok",
        isError: false,
      },
      status,
      say(6, "ok"),
      ctx(1000000),
      end("ok"),
    ],
  },
  {
    name: "plain",
    prompt: "plain sample",
    events: [ready, status, say(7, "sample answer"), ctx(1000000), end("sample answer")],
  },
];
const hb = (n) => ({
  session_id: SID8,
  transcript_path: TP,
  cwd: CWD8,
  prompt_id: pid(n),
  permission_mode: "default",
});
const st = {
  effort: { level: "medium" },
  model: MODEL,
  context_window: { context_window_size: 1000000 },
};
const stop = (text) => ({
  stop_hook_active: false,
  last_assistant_message: text,
  background_tasks: [],
  session_crons: [],
});
const bashOut = {
  stdout: "sample",
  stderr: "",
  interrupted: false,
  isImage: false,
  noOutputExpected: false,
};
const inputsOf = {
  "tool-call": [
    { ...hb(1), hook_event_name: "UserPromptSubmit", prompt: "run sample" },
    {
      ...hb(1),
      ...st,
      hook_event_name: "PreToolUse",
      tool_name: "Bash",
      tool_input: bashIn("echo sample"),
      tool_use_id: tool(1),
    },
    {
      ...hb(1),
      ...st,
      hook_event_name: "PostToolUse",
      tool_name: "Bash",
      tool_input: bashIn("echo sample"),
      tool_response: bashOut,
      tool_use_id: tool(1),
      duration_ms: 26,
    },
    { ...hb(1), ...st, hook_event_name: "Stop", ...stop("ok") },
  ],
  "tool-failure": [
    { ...hb(2), hook_event_name: "UserPromptSubmit", prompt: "fail sample" },
    {
      ...hb(2),
      ...st,
      hook_event_name: "PreToolUse",
      tool_name: "Bash",
      tool_input: bashIn("exit 3"),
      tool_use_id: tool(2),
    },
    {
      ...hb(2),
      ...st,
      hook_event_name: "PermissionRequest",
      tool_name: "Bash",
      tool_input: bashIn("exit 3"),
      permission_suggestions: [
        {
          type: "addRules",
          rules: [{ toolName: "Bash", ruleContent: "exit 3" }],
          behavior: "allow",
          destination: "localSettings",
        },
      ],
    },
    {
      ...hb(2),
      ...st,
      hook_event_name: "PostToolUseFailure",
      tool_name: "Bash",
      tool_input: bashIn("exit 3"),
      tool_use_id: tool(2),
      error: "Exit code 3",
      is_interrupt: false,
      duration_ms: 11,
    },
    { ...hb(2), ...st, hook_event_name: "Stop", ...stop("ok") },
  ],
  subagent: [
    { ...hb(3), hook_event_name: "UserPromptSubmit", prompt: "sub sample" },
    {
      ...hb(3),
      ...st,
      hook_event_name: "PreToolUse",
      tool_name: "Agent",
      tool_input: agentIn,
      tool_use_id: tool(3),
    },
    {
      ...hb(3),
      agent_id: task.taskId,
      agent_type: "general-purpose",
      ...st,
      hook_event_name: "SubagentStop",
      stop_hook_active: false,
      agent_transcript_path: `${CFG}/projects/-home-someone-beta-project/${SID8}/subagents/agent-${task.taskId}.jsonl`,
      last_assistant_message: "ok",
      background_tasks: [],
      session_crons: [],
    },
    {
      ...hb(3),
      ...st,
      hook_event_name: "PostToolUse",
      tool_name: "Agent",
      tool_input: agentIn,
      tool_response: {
        status: "completed",
        prompt: "say sample",
        agentId: task.taskId,
        agentType: "general-purpose",
        content: [{ type: "text", text: "ok" }],
        totalDurationMs: 33,
        totalTokens: 15,
        totalToolUseCount: 0,
      },
      tool_use_id: tool(3),
      duration_ms: 40,
    },
    { ...hb(3), ...st, hook_event_name: "Stop", ...stop("ok") },
  ],
  plain: [
    { ...hb(4), hook_event_name: "UserPromptSubmit", prompt: "plain sample" },
    { ...hb(4), ...st, hook_event_name: "Stop", ...stop("sample answer") },
  ],
};
let seq8 = 0;
const history8 = [];
for (const t of turns) {
  history8.push({ seq: ++seq8, event: { kind: "userPrompt", text: t.prompt } });
  for (const e of t.events) history8.push({ seq: ++seq8, event: e });
  put(`history/${t.name}.json`, json({ history: history8.slice(), inputs: inputsOf[t.name] }));
}

// Other agents (P8-S2 E8): a made-up file of every documented name, under home/ (the home folder
// or the agent's variable), project/ and system/ (the system root), in each notation; the files
// that hold only sign-in data are present too, so a test sees they are never listed.
const FAKE = "FAKE_TOKEN_0000000000000000";
const toml = (o) =>
  `${Object.entries(o)
    .map(([k, v]) => `${k} = ${JSON.stringify(v)}`)
    .join("\n")}\n`;
const mdx = (t) => `# Sample\n\n${t}\n`;
const others = {
  "codex-acp": {
    "home/.codex/config.toml": toml({ model: "sample-model", api_key: FAKE }),
    "home/.codex/AGENTS.md": mdx("Sample user instructions."),
    "home/.codex/auth.json": json({ OPENAI_API_KEY: FAKE }),
    "project/.codex/config.toml": toml({ model: "sample-model" }),
    "project/AGENTS.md": mdx("Sample project instructions."),
  },
  gemini: {
    "home/.gemini/settings.json": json({ model: { name: "sample-model" }, apiKey: FAKE }),
    "home/.gemini/GEMINI.md": mdx("Sample user context."),
    "home/.gemini/commands/sample.toml": toml({ description: "Sample", prompt: "Say sample." }),
    "home/.gemini/commands/nested/deep.toml": toml({ prompt: "Say deep." }),
    "home/.gemini/.env": `GEMINI_API_KEY=${FAKE}\n`,
    "home/.gemini/oauth_creds.json": json({ access_token: FAKE }),
    "home/.gemini/google_accounts.json": json({ active: "someone@example.invalid" }),
    "home/.gemini/gemini-credentials.json": json({ token: FAKE }),
    "home/.gemini/mcp-oauth-tokens.json": json({ token: FAKE }),
    "project/.gemini/settings.json": `// JSON with comments\n${json({ sample: true })}`,
    "project/GEMINI.md": mdx("Sample project context."),
    "project/.gemini/commands/sample.toml": toml({ prompt: "Say project sample." }),
    "project/.env": `SAMPLE_SECRET=${FAKE}\n`,
    "system/GeminiCli/settings.json": json({ sample: "macos system" }),
    "system/GeminiCli/system-defaults.json": json({ sample: "macos defaults" }),
    "system/gemini-cli/settings.json": json({ sample: "system" }),
    "system/gemini-cli/system-defaults.json": json({ sample: "defaults" }),
  },
  qwen: {
    "home/.qwen/settings.json": json({
      model: { name: "sample-model" },
      security: { auth: { apiKey: FAKE } },
    }),
    "home/.qwen/QWEN.md": mdx("Sample user context."),
    "home/.qwen/.env": `OPENAI_API_KEY=${FAKE}\n`,
    "home/.qwen/oauth_creds.json": json({ access_token: FAKE }),
    "home/.qwen/mcp-oauth-tokens.json": json({ token: FAKE }),
    "home/.qwen/subscription_credentials.json": json({ token: FAKE }),
    "home/.qwen/installation_id": "00000000-0000-4000-8000-000000000000\n",
    "project/.qwen/settings.json": json({ sample: true }),
    "project/QWEN.md": mdx("Sample project context."),
    "system/QwenCode/settings.json": json({ sample: "macos system" }),
    "system/qwen-code/settings.json": json({ sample: "system" }),
    "system/qwen-code/system-defaults.json": json({ sample: "defaults" }),
  },
  opencode: {
    "home/.config/opencode/opencode.json": json({
      model: "sample/model",
      provider: { sample: { options: { apiKey: FAKE } } },
    }),
    "home/.config/opencode/opencode.jsonc": `{\n  // sample comment\n  "theme": "sample",\n}\n`,
    "home/.config/opencode/AGENTS.md": mdx("Sample user rules."),
    "home/.local/share/opencode/auth.json": json({ sample: { type: "api", key: FAKE } }),
    "project/opencode.json": json({ sample: true }),
    "project/.opencode/opencode.jsonc": `{ "sample": true, }\n`,
    "project/AGENTS.md": mdx("Sample project rules."),
    "project/.opencode/agent/sample.md": md("sample", "Sample agent"),
    "project/.opencode/command/sample.md": cmd("Sample command"),
    "system/opencode/opencode.json": json({ sample: "system" }),
  },
  copilot: {
    "home/.copilot/settings.json": json({ model: "sample-model" }),
    "home/.copilot/mcp-config.json": json({
      mcpServers: { sample: { command: "echo", env: { SAMPLE_TOKEN: FAKE } } },
    }),
    "home/.copilot/lsp-config.json": json({ lspServers: {} }),
    "home/.copilot/copilot-instructions.md": mdx("Sample personal instructions."),
    "home/.copilot/instructions/sample.instructions.md": mdx("Sample extra instructions."),
    "home/.copilot/agents/sample.agent.md": md("sample", "Sample agent"),
    "home/.copilot/skills/sample/SKILL.md": md("sample", "Sample skill"),
    "home/.copilot/config.json": json({
      logged_in_users: [{ host: "https://example.invalid", login: "someone" }],
      token: FAKE,
    }),
    "home/.copilot/providers.json": json({ providers: [{ name: "sample", apiKey: FAKE }] }),
    "home/.copilot/mcp-oauth-config/sample.json": json({ token: FAKE }),
    "home/.copilot/mcp-secrets/index.json": json({ token: FAKE }),
    "project/.github/copilot-instructions.md": mdx("Sample repository instructions."),
    "project/.github/copilot/settings.json": json({ sample: true }),
    "project/.github/copilot/settings.local.json": json({ sample: "local" }),
    "project/.github/mcp.json": json({ mcpServers: {} }),
    "project/AGENTS.md": mdx("Sample project instructions."),
  },
  "vibe-acp": {
    "home/.vibe/config.toml": toml({ active_model: "sample-model", api_key: FAKE }),
    "home/.vibe/AGENTS.md": mdx("Sample user instructions."),
    "home/.vibe/.env": `MISTRAL_API_KEY=${FAKE}\n`,
    "home/.vibe/oidc_tokens.json": json({ access_token: FAKE }),
    "home/.vibe/oidc_tokens.sealed.json": json({ sealed: FAKE }),
    "home/.vibe/mcp_oauth_tokens.json": json({ token: FAKE }),
    "home/.vibe/auth_mechanism.json": json({ mechanism: "sample" }),
    "project/.vibe/config.toml": toml({ active_model: "sample-model" }),
    "project/AGENTS.md": mdx("Sample project instructions."),
  },
  kimi: {
    "home/.kimi-code/config.toml": toml({ default_model: "sample-model", api_key: FAKE }),
    "home/.kimi-code/mcp.json": json({ mcpServers: {} }),
    "home/.kimi-code/AGENTS.md": mdx("Sample user instructions."),
    "home/.agents/AGENTS.md": mdx("Sample shared user instructions."),
    "home/.kimi-code/credentials/kimi-code.json": json({ access_token: FAKE }),
    "home/.kimi-code/credentials/mcp/sample-tokens.json": json({ access_token: FAKE }),
    "home/.kimi-code/device_id": "00000000000000000000000000000000\n",
    "project/.kimi-code/AGENTS.md": mdx("Sample project instructions."),
    "project/.kimi-code/mcp.json": json({ mcpServers: {} }),
    "project/AGENTS.md": mdx("Sample project instructions."),
    "project/agents.md": mdx("Sample lower-case instructions."),
  },
};
for (const [agent, files] of Object.entries(others)) {
  for (const [path, text] of Object.entries(files)) put(`others/${agent}/${path}`, text);
}
