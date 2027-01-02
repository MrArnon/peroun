import type { AgentEvent, ModelOption, SlashCommand } from "../agent-types";
import type { AgentHistoryEntry, Profile, SessionRow } from "../api";
import { COLLAPSE_DEFAULT_KEY, COLLAPSED_KEY, HIDDEN_KEY } from "../groupPrefs";
import { EMPTY_LAYOUT, type Layout } from "../workspace/store";
import { AGENT_STATES, AGENT_TITLES, type AgentScene, agentScene } from "./agents";
import { COMPOSER_STATES, COMPOSER_TITLES, type ComposerState, composerScene } from "./composer";
import { CONFIG_STATES, CONFIG_TITLES, type ConfigState, configScene } from "./configs";
import { EDITOR_STATES, EDITOR_TITLES, type EditorState, editorScene } from "./editors";
import type { Scene } from "./fake";
import { FOLLOW_UP_STATES, FOLLOW_UP_TITLES, type FollowUpState, followUpScene } from "./followUp";
import { longManagerScene, managerScene } from "./manager";
import { chatTab, dir, HOUR, history, live, ready } from "./parts";
import {
  ALPHA_EDITOR,
  RELEASE_STATES,
  RELEASE_TITLES,
  type ReleaseState,
  releaseScene,
  withChatTasks,
} from "./release";
import {
  RELEASE11_STATES,
  RELEASE11_TITLES,
  type Release11State,
  release11Scene,
} from "./release11";
import { P11_STATES, P11_TITLES, type P11State, p11Scene } from "./release111";
import { isP12State, P12_STATES, P12_TITLES, type P12State, p12Scene } from "./release120";
import { isR130State, R130_STATES, R130_TITLES, type R130State, r130Scene } from "./release130";
import {
  isR130DraftsState,
  R130_DRAFTS_STATES,
  R130_DRAFTS_TITLES,
  type R130DraftsState,
  r130DraftsScene,
} from "./release130Drafts";
import {
  isR130QuitState,
  R130_QUIT_STATES,
  R130_QUIT_TITLES,
  type R130QuitState,
  r130QuitScene,
} from "./release130Quit";
import { isR131State, R131_STATES, R131_TITLES, type R131State, r131Scene } from "./release131";
import {
  isR131ChooserState,
  R131_CHOOSER_STATES,
  R131_CHOOSER_TITLES,
  type R131ChooserState,
  r131ChooserScene,
} from "./release131Chooser";
import { VIEWER_STATES, VIEWER_TITLES, type ViewerState, viewerScene } from "./viewers";

export type DemoState =
  | "empty"
  | "chat"
  | "chat-tasks"
  | "mode-menu"
  | "model-menu"
  | "effort-menu"
  | "first-prompt"
  | "groups"
  | "live"
  | "attention"
  | "settings"
  | "new-session"
  | "profile-error"
  | CheckState
  | ManagerState
  | ComposerState
  | ViewerState
  | FollowUpState
  | EditorState
  | AgentScene
  | ConfigState
  | ReleaseState
  | Release11State
  | P11State
  | P12State
  | R130State
  | R130QuitState
  | R130DraftsState
  | R131State
  | R131ChooserState;

/** Scenes of the Plugins and MCP manager. */
export const MANAGER_STATES = [
  "plugins",
  "plugin-details",
  "install-menu",
  "reload-banner",
  "marketplaces",
  "mcp-servers",
  "mcp-details-keychain",
  "mcp-details-config",
  "mcp-add-program",
  "mcp-add-web",
  "problem-marker",
  "available-long",
  "available-filter",
  "available-details",
  "actions-menu-last-row",
  "mcp-actions-menu",
] as const;
export type ManagerState = (typeof MANAGER_STATES)[number];

/** Scenes for the layout check: long text in chat cards, and the notification status lines. */
export const CHECK_STATES = ["long-text", "notifications", "modes"] as const;
export type CheckState = (typeof CHECK_STATES)[number];

export { AGENT_STATES, type AgentScene } from "./agents";
export { COMPOSER_STATES, type ComposerState } from "./composer";
export { CONFIG_STATES, type ConfigState } from "./configs";
export { EDITOR_STATES, type EditorState } from "./editors";
export { FOLLOW_UP_STATES, type FollowUpState } from "./followUp";
export { RELEASE_STATES, type ReleaseState } from "./release";
export { RELEASE11_STATES, type Release11State } from "./release11";
export { P11_STATES, type P11State } from "./release111";
export { P12_STATES, type P12State } from "./release120";
export { VIEWER_STATES, type ViewerState } from "./viewers";

export const DEMO_STATES: { id: DemoState; title: string }[] = [
  { id: "empty", title: "Empty app with the brand mark" },
  { id: "chat", title: "Two panes: mode pill, model and effort, file links, word diff" },
  { id: "chat-tasks", title: "The two panes with background tasks in the first session" },
  { id: "mode-menu", title: "Mode menu with More open" },
  { id: "model-menu", title: "Model picker" },
  { id: "effort-menu", title: "Effort picker" },
  {
    id: "first-prompt",
    title: "New folder before the first prompt: git notice and slash commands",
  },
  { id: "groups", title: "Sidebar groups: one collapsed, one hidden, group menu open" },
  { id: "live", title: "Live: remove buttons, closed sessions and Clear closed" },
  { id: "attention", title: "Needs you, Finished and Failed on tabs and Live sessions" },
  { id: "settings", title: "Settings, with a hidden repository" },
  { id: "new-session", title: "New session dialog" },
  { id: "profile-error", title: "Profile form with a validation error" },
  { id: "plugins", title: "Plugins: on, off, problem, managed, update and busy" },
  { id: "plugin-details", title: "Plugin details with the context cost and parts" },
  { id: "install-menu", title: "Available plugins with the install scope menu open" },
  { id: "reload-banner", title: "Reload banner after a plugin change" },
  { id: "marketplaces", title: "Marketplaces of each source kind" },
  { id: "mcp-servers", title: "MCP servers with every badge" },
  { id: "mcp-details-keychain", title: "MCP server details: values in the keychain" },
  { id: "mcp-details-config", title: "MCP server details: values in the config file" },
  { id: "mcp-add-program", title: "Add an MCP server: local program" },
  { id: "mcp-add-web", title: "Add an MCP server: web address" },
  { id: "problem-marker", title: "Problem marker on Plugins and MCP" },
  { id: "available-long", title: "Available plugins: 5,000 from three marketplaces" },
  { id: "available-filter", title: "Available plugins with a marketplace and a search" },
  { id: "available-details", title: "Available plugin details with both cost lines" },
  { id: "actions-menu-last-row", title: "Actions menu on the last installed plugin" },
  { id: "mcp-actions-menu", title: "Actions menu on an MCP server" },
  { id: "long-text", title: "Long paths, URLs, commands and tables in chat cards" },
  { id: "notifications", title: "Notification settings with a problem and a test result" },
  { id: "modes", title: "Mode colours beside Needs you and Failed" },
  ...COMPOSER_STATES.map((id) => ({ id, title: COMPOSER_TITLES[id] })),
  ...VIEWER_STATES.map((id) => ({ id, title: VIEWER_TITLES[id] })),
  ...FOLLOW_UP_STATES.map((id) => ({ id, title: FOLLOW_UP_TITLES[id] })),
  ...EDITOR_STATES.map((id) => ({ id, title: EDITOR_TITLES[id] })),
  ...AGENT_STATES.map((id) => ({ id, title: AGENT_TITLES[id] })),
  ...CONFIG_STATES.map((id) => ({ id, title: CONFIG_TITLES[id] })),
  ...RELEASE_STATES.map((id) => ({ id, title: RELEASE_TITLES[id] })),
  ...RELEASE11_STATES.map((id) => ({ id, title: RELEASE11_TITLES[id] })),
  ...P11_STATES.map((id) => ({ id, title: P11_TITLES[id] })),
  ...P12_STATES.map((id) => ({ id, title: P12_TITLES[id] })),
  ...R130_STATES.map((id) => ({ id, title: R130_TITLES[id] })),
  ...R130_QUIT_STATES.map((id) => ({ id, title: R130_QUIT_TITLES[id] })),
  ...R130_DRAFTS_STATES.map((id) => ({ id, title: R130_DRAFTS_TITLES[id] })),
  ...R131_STATES.map((id) => ({ id, title: R131_TITLES[id] })),
  ...R131_CHOOSER_STATES.map((id) => ({ id, title: R131_CHOOSER_TITLES[id] })),
];

const EFFORTS = ["low", "medium", "high", "xhigh", "max"];

const MODELS: ModelOption[] = [
  {
    value: "default",
    displayName: "Default",
    description: "The provider's recommended model",
    effortLevels: EFFORTS,
    resolvedModel: "demo-medium-1",
  },
  {
    value: "demo-medium",
    displayName: "Medium model",
    description: "Balanced speed and depth",
    effortLevels: EFFORTS,
    resolvedModel: "demo-medium-1",
  },
  {
    value: "demo-large",
    displayName: "Large model",
    description: "Most capable, for complex work",
    effortLevels: EFFORTS,
  },
  {
    value: "demo-small",
    displayName: "Small model",
    description: "Fastest, for quick answers",
    effortLevels: [],
  },
];

const COMMANDS: SlashCommand[] = [
  { name: "clear", description: "Start a fresh conversation", argumentHint: "" },
  { name: "compact", description: "Summarise the conversation so far", argumentHint: "[focus]" },
  { name: "config", description: "Open the agent's settings", argumentHint: "" },
  { name: "context", description: "Show how much of the context is in use", argumentHint: "" },
  { name: "cost", description: "Show the cost of this session", argumentHint: "" },
  { name: "init", description: "Write a guide to this project for the agent", argumentHint: "" },
  { name: "review", description: "Review the changes on this branch", argumentHint: "[branch]" },
];

const models = (current: string | null, effort: string | null): AgentEvent => ({
  kind: "models",
  models: MODELS,
  current,
  effort,
});

const commands: AgentEvent = { kind: "commands", commands: COMMANDS };

const gitNotice = (name: string): AgentEvent => ({
  kind: "notice",
  text: `Created a git repository in ${dir(name)}`,
});

const PROFILES: Profile[] = [
  {
    id: "inherit",
    name: "Use my settings",
    kind: { type: "inherit" },
    models: null,
    hasSecret: false,
  },
  {
    id: "team-gateway",
    name: "Team gateway",
    kind: { type: "gateway", baseUrl: "https://gateway.example.test" },
    models: { opus: null, sonnet: "demo-medium", haiku: null },
    hasSecret: true,
  },
  {
    id: "cloud",
    name: "Cloud models",
    kind: { type: "bedrock", region: "region-1", awsProfile: null },
    models: null,
    hasSecret: false,
  },
];

function recentSessions(now: number): SessionRow[] {
  const row = (id: string, title: string, repo: string, hoursAgo: number): SessionRow => ({
    id,
    parentId: null,
    title,
    cwd: dir(repo),
    projectCwd: dir(repo),
    gitBranch: "main",
    updatedMs: now - hoursAgo * HOUR,
    userMessages: 4,
    childCount: 0,
  });
  return [
    row("h1", "Add a retry to the sync job", "alpha", 1),
    row("h2", "Explain the cache eviction order", "alpha", 5),
    row("h3", "Rename the settings keys", "beta", 26),
    row("h4", "Split the settings page", "beta", 30),
    row("h5", "Draft release notes", "gamma", 50),
    row("h6", "Tidy the build script", "delta", 70),
    row("h7", "Explain the retry backoff", "delta", 75),
  ];
}

const ALPHA_FILES = ["src/config.ts", "src/config.test.ts", "README.md", "scripts/release.sh"].map(
  (f) => `${dir("alpha")}/${f}`,
);

const ALPHA = history(
  ready("alpha"),
  models("demo-medium", "high"),
  commands,
  { kind: "hook", event: "SessionStart", name: "load-context", outcome: "success" },
  { kind: "userPrompt", text: "Make the config loader ignore blank lines, and add a test." },
  {
    kind: "assistantMessage",
    messageId: "a1",
    blocks: [
      { type: "thinking", text: "Find the loader first, then the existing tests." },
      { type: "text", text: "I'll look at the loader and its tests first." },
      {
        type: "toolUse",
        id: "t1",
        name: "Read",
        input: { file_path: `${dir("alpha")}/src/config.ts` },
      },
      {
        type: "toolUse",
        id: "t2",
        name: "Read",
        input: { file_path: `${dir("alpha")}/src/config.test.ts` },
      },
      { type: "toolUse", id: "t3", name: "Grep", input: { pattern: "parseLine", path: "src" } },
    ],
  },
  { kind: "toolResult", toolUseId: "t1", text: "42 lines", isError: false },
  { kind: "toolResult", toolUseId: "t2", text: "30 lines", isError: false },
  { kind: "toolResult", toolUseId: "t3", text: "src/config.ts:12", isError: false },
  {
    kind: "assistantMessage",
    messageId: "a2",
    blocks: [
      {
        type: "text",
        text: "`parseLine` in src/config.ts:12 treats an empty line as a key with no value. I'll skip blank lines and trim the rest. The steps in scripts/release.sh are not affected.",
      },
      {
        type: "toolUse",
        id: "t4",
        name: "Edit",
        input: {
          file_path: `${dir("alpha")}/src/config.ts`,
          old_string:
            "const limit = 3;\nfor (const line of lines) {\n  entries.push(parseLine(line));\n}",
          new_string:
            'const limit = 5;\nfor (const line of lines) {\n  if (line.trim() === "") continue;\n  entries.push(parseLine(line.trim()));\n}',
        },
      },
    ],
  },
  { kind: "toolResult", toolUseId: "t4", text: "Updated 1 file", isError: false },
  {
    kind: "hook",
    event: "PostToolUse",
    name: "format",
    outcome: "success",
    output: "Formatted src/config.ts",
  },
  {
    kind: "assistantMessage",
    messageId: "a3",
    blocks: [
      { type: "text", text: "Now I'll run the tests." },
      {
        type: "toolUse",
        id: "t5",
        name: "Bash",
        input: { command: "npm test", description: "Run the test suite" },
      },
    ],
  },
  {
    kind: "permissionRequest",
    requestId: "r1",
    toolName: "Bash",
    input: { command: "npm test", description: "Run the test suite" },
    canAllowAlways: true,
  },
);

const BETA = history(
  ready("beta", "default"),
  models("default", null),
  commands,
  { kind: "userPrompt", text: "Plan how to split the settings page into sections." },
  {
    kind: "assistantMessage",
    messageId: "b1",
    blocks: [{ type: "text", text: "Before I plan this, one question about the layout." }],
  },
  {
    kind: "questionRequest",
    requestId: "q1",
    questions: [
      {
        question: "Where should the section links go?",
        header: "Navigation",
        multiSelect: false,
        options: [
          { label: "Sidebar", description: "A list of sections beside the page" },
          { label: "Tabs", description: "A row of tabs above the page" },
        ],
      },
    ],
  },
  {
    kind: "planRequest",
    requestId: "p1",
    plan: "## Plan\n\n1. Move each group of settings into its own section.\n2. Add a link per section.\n3. Keep the current keys so saved settings still load.",
  },
);

const LONG_PATH = `${dir("omega")}/${Array.from({ length: 14 }, (_, n) => `nested-folder-level-${n + 1}`).join("/")}/a-file-name-without-any-spaces-at-all.config.json`;
const LONG_URL = `https://docs.example.test/reference/${"very-long-section-name-".repeat(8)}end?query=${"x".repeat(60)}`;
const LONG_COMMAND = `node scripts/check.js --input ${LONG_PATH} --report=${"report-part-".repeat(10)}end.txt`;
const WIDE_TABLE = `| ${Array.from({ length: 12 }, (_, n) => `Column number ${n + 1}`).join(" | ")} |\n|${" --- |".repeat(12)}\n| ${Array.from({ length: 12 }, (_, n) => `value ${n + 1}`).join(" | ")} |`;

const LONG = history(
  ready("omega"),
  models("demo-medium", "high"),
  { kind: "userPrompt", text: `Check ${LONG_PATH} against ${LONG_URL}` },
  {
    kind: "assistantMessage",
    messageId: "l1",
    blocks: [{ type: "toolUse", id: "l-t1", name: "Read", input: { file_path: LONG_PATH } }],
  },
  { kind: "toolResult", toolUseId: "l-t1", text: `Read ${LONG_PATH}: 12 lines`, isError: false },
  {
    kind: "questionRequest",
    requestId: "l-q1",
    questions: [
      {
        question: `Which file should the check use? The config sits at ${LONG_PATH}`,
        header: "Source",
        multiSelect: false,
        options: [
          { label: LONG_PATH, description: `The file in the folder, as found at ${LONG_PATH}` },
          { label: LONG_URL, description: `The published copy at ${LONG_URL}` },
        ],
      },
    ],
  },
  {
    kind: "planRequest",
    requestId: "l-p1",
    plan: `## Plan\n\n${WIDE_TABLE}\n\n\`\`\`\n${LONG_COMMAND}\n\`\`\`\n\nThen read ${LONG_URL} and compare.`,
  },
  {
    kind: "permissionRequest",
    requestId: "l-r1",
    toolName: "Bash",
    input: { command: LONG_COMMAND, description: "Run the check" },
    canAllowAlways: true,
  },
);

// A session that has not had its first prompt: no `ready` yet, so no mode pill.
const OMEGA = history(gitNotice("omega"), commands, models(null, null));

const brief = (name: string, prompt: string, reply: string, done = false) =>
  history(
    ready(name),
    { kind: "userPrompt", text: prompt },
    {
      kind: "assistantMessage",
      messageId: `${name}-1`,
      blocks: [{ type: "text", text: reply }],
    },
    ...(done ? [{ kind: "turnEnd", isError: false, durationMs: 1800 } as const] : []),
  );

const closedBrief = (name: string, prompt: string, reply: string): AgentHistoryEntry[] => [
  ...brief(name, prompt, reply, true),
  { seq: 5, event: { kind: "closed", reason: "exited" } },
];

const moded = (name: string, mode: string, prompt: string, reply: string, ask = false) =>
  history(
    ready(name, mode),
    models("demo-medium", "high"),
    { kind: "userPrompt", text: prompt },
    {
      kind: "assistantMessage",
      messageId: `${name}-1`,
      blocks: [{ type: "text", text: reply }],
    },
    ask
      ? {
          kind: "permissionRequest",
          requestId: `${name}-r1`,
          toolName: "Bash",
          input: { command: "npm test", description: "Run the test suite" },
          canAllowAlways: true,
        }
      : { kind: "turnEnd", isError: false, durationMs: 1800 },
  );

const MODE_PANES: [string, string, string, string][] = [
  ["alpha", "plan", "Plan the cache split.", "Here is a plan in three steps."],
  ["beta", "auto", "Run the tests.", "Running the suite now."],
  ["gamma", "acceptEdits", "Fix the typo in the guide.", "Fixed the typo."],
  ["delta", "default", "Explain the retry order.", "Retries go oldest first."],
  ["epsilon", "bypassPermissions", "Tidy the scripts.", "Tidied four scripts."],
];

export type DemoScene = Scene & { layout: Layout };

const isComposerState = (s: DemoState): s is ComposerState =>
  (COMPOSER_STATES as readonly string[]).includes(s);

const isViewerState = (s: DemoState): s is ViewerState =>
  (VIEWER_STATES as readonly string[]).includes(s);

const isFollowUpState = (s: DemoState): s is FollowUpState =>
  (FOLLOW_UP_STATES as readonly string[]).includes(s);

const isEditorState = (s: DemoState): s is EditorState =>
  (EDITOR_STATES as readonly string[]).includes(s);

const isAgentScene = (s: DemoState): s is AgentScene =>
  (AGENT_STATES as readonly string[]).includes(s);

const isConfigState = (s: DemoState): s is ConfigState =>
  (CONFIG_STATES as readonly string[]).includes(s);

const isReleaseState = (s: DemoState): s is ReleaseState =>
  (RELEASE_STATES as readonly string[]).includes(s);

const isRelease11State = (s: DemoState): s is Release11State =>
  (RELEASE11_STATES as readonly string[]).includes(s);

const isP11State = (s: DemoState): s is P11State => (P11_STATES as readonly string[]).includes(s);

const twoPanes: Layout = {
  panes: [
    { tabs: [chatTab("alpha")], active: chatTab("alpha") },
    { tabs: [chatTab("beta")], active: chatTab("beta") },
  ],
  focus: 0,
};

export function sceneFor(state: DemoState, now: number): DemoScene {
  const base = {
    repos: [dir("alpha"), dir("beta"), dir("gamma")],
    profiles: PROFILES.map((p) => ({ ...p })),
    sessions: recentSessions(now),
    files: ALPHA_FILES,
    storage: {},
  };
  const chat: DemoScene = {
    ...base,
    live: [live("alpha", "waiting", "team-gateway"), live("beta", "waiting", null, null)],
    history: { "demo-alpha": ALPHA, "demo-beta": BETA },
    layout: twoPanes,
  };
  if (isComposerState(state)) return composerScene(state, base, chat);
  if (isViewerState(state)) return viewerScene(state, base);
  if (isFollowUpState(state)) return followUpScene(state, base);
  if (isEditorState(state)) return editorScene(state, base);
  if (isAgentScene(state)) return agentScene(state, base, now);
  if (isConfigState(state)) return configScene(state, base);
  if (isReleaseState(state)) return releaseScene(state, base, chat);
  if (isRelease11State(state)) return release11Scene(state, base, now);
  if (isP11State(state)) return p11Scene(state, base, now);
  if (isP12State(state)) return p12Scene(state, chat);
  if (isR130State(state)) return r130Scene(state, base, chat, now);
  if (isR130QuitState(state)) return r130QuitScene(state, base, chat, now);
  if (isR130DraftsState(state)) return r130DraftsScene(state, base, chat, now);
  if (isR131State(state)) return r131Scene(state, base, chat);
  if (isR131ChooserState(state)) return r131ChooserScene(state, base, chat);
  switch (state) {
    case "empty":
    case "new-session":
      return { ...base, live: [], history: {}, layout: EMPTY_LAYOUT };
    case "chat":
      return { ...chat, editor: ALPHA_EDITOR };
    case "chat-tasks":
      return {
        ...chat,
        history: { ...chat.history, "demo-alpha": withChatTasks(ALPHA) },
        editor: ALPHA_EDITOR,
      };
    case "mode-menu":
    case "model-menu":
    case "effort-menu":
    case "profile-error":
      return chat;
    case "settings":
      return { ...chat, storage: { [HIDDEN_KEY]: JSON.stringify(["gamma"]) } };
    case "plugins":
    case "plugin-details":
    case "install-menu":
    case "reload-banner":
    case "marketplaces":
    case "mcp-servers":
    case "mcp-details-keychain":
    case "mcp-details-config":
    case "mcp-add-program":
    case "mcp-add-web":
    case "problem-marker":
      return { ...chat, ext: managerScene(now) };
    case "available-long":
    case "available-filter":
    case "available-details":
    case "mcp-actions-menu":
      return { ...chat, ext: longManagerScene(now) };
    case "actions-menu-last-row":
      return { ...chat, ext: longManagerScene(now, 40) };
    case "long-text":
      return {
        ...base,
        live: [live("omega", "waiting")],
        history: { "demo-omega": LONG },
        layout: { panes: [{ tabs: [chatTab("omega")], active: chatTab("omega") }], focus: 0 },
      };
    case "notifications":
      return { ...chat, notify: { outcome: "failed", reason: "noService" } };
    case "modes":
      return {
        ...base,
        live: [
          ...MODE_PANES.map(([name, mode]) =>
            live(
              name,
              name === "beta" ? "waiting" : "ready",
              null,
              mode === "bypassPermissions" ? null : mode,
            ),
          ),
          live("zeta", "running"),
        ],
        history: {
          ...Object.fromEntries(
            MODE_PANES.map(([name, mode, prompt, reply]) => [
              `demo-${name}`,
              moded(name, mode, prompt, reply, name === "beta"),
            ]),
          ),
          "demo-zeta": brief("zeta", "Rebuild the index.", "Starting the rebuild."),
        },
        layout: {
          panes: [
            { tabs: [chatTab("alpha")], active: chatTab("alpha") },
            { tabs: [chatTab("beta")], active: chatTab("beta") },
            { tabs: [chatTab("gamma")], active: chatTab("gamma") },
            { tabs: [chatTab("delta"), chatTab("epsilon")], active: chatTab("delta") },
          ],
          focus: 0,
        },
      };
    case "groups":
      return {
        ...chat,
        storage: {
          [COLLAPSE_DEFAULT_KEY]: "false",
          [COLLAPSED_KEY]: JSON.stringify(["beta"]),
          [HIDDEN_KEY]: JSON.stringify(["gamma"]),
        },
      };
    case "first-prompt":
      return {
        ...base,
        live: [live("omega", "ready")],
        history: { "demo-omega": OMEGA },
        layout: { panes: [{ tabs: [chatTab("omega")], active: chatTab("omega") }], focus: 0 },
      };
    case "live":
      return {
        ...base,
        live: [
          live("payments-reconciliation-service", "running"),
          live("alpha", "waiting"),
          live("beta", "closed"),
          live("gamma", "running"),
        ],
        history: {
          "demo-payments-reconciliation-service": brief(
            "payments-reconciliation-service",
            "Check the nightly job.",
            "Reading the job log now.",
          ),
          "demo-alpha": ALPHA,
          "demo-beta": closedBrief("beta", "Rename the keys.", "Renamed all six keys."),
          "demo-gamma": brief("gamma", "Rebuild the index.", "Starting the rebuild."),
        },
        layout: {
          panes: [
            {
              tabs: [chatTab("payments-reconciliation-service"), chatTab("gamma")],
              active: chatTab("payments-reconciliation-service"),
            },
          ],
          focus: 0,
        },
      };
    case "attention":
      return {
        ...base,
        live: [
          live("alpha", "ready"),
          live("beta", "waiting"),
          live("gamma", "running"),
          live("delta", "running"),
        ],
        history: {
          "demo-alpha": brief(
            "alpha",
            "Summarise the open questions.",
            "There are two: the retry limit and the log format.",
            true,
          ),
          "demo-beta": ALPHA,
          "demo-gamma": brief("gamma", "Update the changelog.", "Adding the entries now."),
          "demo-delta": brief("delta", "Rebuild the index.", "Starting the rebuild."),
        },
        layout: {
          panes: [
            {
              tabs: ["alpha", "beta", "gamma", "delta"].map(chatTab),
              active: chatTab("alpha"),
            },
          ],
          focus: 0,
        },
      };
  }
}
