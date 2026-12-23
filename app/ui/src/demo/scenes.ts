import type { AgentEvent } from "../agent-types";
import type { AgentHistoryEntry, HostEntry, LiveSession, Profile, SessionRow } from "../api";
import { EMPTY_LAYOUT, type Layout } from "../workspace/store";
import type { Scene } from "./fake";

export type DemoState =
  "empty" | "chat" | "attention" | "settings" | "new-session" | "profile-error";

export const DEMO_STATES: { id: DemoState; title: string }[] = [
  { id: "empty", title: "Empty app" },
  { id: "chat", title: "Two panes with chat, cards, tool group, diff and hooks" },
  { id: "attention", title: "Needs you, Finished and Failed on tabs and Live sessions" },
  { id: "settings", title: "Settings" },
  { id: "new-session", title: "New session dialog" },
  { id: "profile-error", title: "Profile form with a validation error" },
];

const HOUR = 3_600_000;

const live = (
  name: string,
  state: LiveSession["state"],
  profileId: string | null = null,
): LiveSession => ({
  key: `demo-${name}`,
  cwd: `/work/${name}`,
  resumeId: null,
  agentSessionId: `demo-session-${name}`,
  profileId,
  state,
});

const chatTab = (name: string) => `chat:demo-${name}`;

function history(...events: (AgentEvent | HostEntry)[]): AgentHistoryEntry[] {
  return events.map((event, n) => ({ seq: n + 1, event }));
}

const ready = (name: string): AgentEvent => ({
  kind: "ready",
  agentSessionId: `demo-${name}`,
  model: "demo-model",
  permissionMode: "default",
  cwd: `/work/${name}`,
  mcpServers: [],
  slashCommands: [],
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
    models: { opus: null, sonnet: "demo-sonnet", haiku: null },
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
    cwd: `/work/${repo}`,
    projectCwd: `/work/${repo}`,
    gitBranch: "main",
    updatedMs: now - hoursAgo * HOUR,
    userMessages: 4,
    childCount: 0,
  });
  return [
    row("h1", "Add a retry to the sync job", "alpha", 1),
    row("h2", "Explain the cache eviction order", "alpha", 5),
    row("h3", "Rename the settings keys", "beta", 26),
    row("h4", "Draft release notes", "gamma", 50),
  ];
}

const ALPHA = history(
  ready("alpha"),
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
        input: { file_path: "/work/alpha/src/config.ts" },
      },
      {
        type: "toolUse",
        id: "t2",
        name: "Read",
        input: { file_path: "/work/alpha/src/config.test.ts" },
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
        text: "`parseLine` treats an empty line as a key with no value. I'll skip those before parsing.",
      },
      {
        type: "toolUse",
        id: "t4",
        name: "Edit",
        input: {
          file_path: "/work/alpha/src/config.ts",
          old_string: "for (const line of lines) {\n  entries.push(parseLine(line));\n}",
          new_string:
            'for (const line of lines) {\n  if (line.trim() === "") continue;\n  entries.push(parseLine(line));\n}',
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
  ready("beta"),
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

export type DemoScene = Scene & { layout: Layout };

export function sceneFor(state: DemoState, now: number): DemoScene {
  const base = {
    repos: ["/work/alpha", "/work/beta", "/work/gamma"],
    profiles: PROFILES.map((p) => ({ ...p })),
    sessions: recentSessions(now),
  };
  switch (state) {
    case "empty":
    case "new-session":
      return { ...base, live: [], history: {}, layout: EMPTY_LAYOUT };
    case "chat":
    case "settings":
    case "profile-error":
      return {
        ...base,
        live: [live("alpha", "waiting", "team-gateway"), live("beta", "waiting")],
        history: { "demo-alpha": ALPHA, "demo-beta": BETA },
        layout: {
          panes: [
            { tabs: [chatTab("alpha")], active: chatTab("alpha") },
            { tabs: [chatTab("beta")], active: chatTab("beta") },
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
