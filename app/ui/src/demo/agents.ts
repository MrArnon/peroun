import type { AgentEvent, AuthMethod, ConfigOption, PlanEntry } from "../agent-types";
import type { HostEntry, LiveSession, SessionRow } from "../api";
import { COLLAPSE_DEFAULT_KEY, COLLAPSED_KEY } from "../groupPrefs";
import { EMPTY_LAYOUT, type Layout } from "../workspace/store";
import { AGENT_KEY, type AgentsFake, DEMO_AGENTS } from "./fakeAgents";
import { chatTab, dir, HOUR, history, live } from "./parts";
import type { DemoScene } from "./scenes";

/** Scenes of another agent's sessions, its listing and its settings. */
export const AGENT_STATES = [
  "agent-turn",
  "agent-plan",
  "agent-permission",
  "agent-sign-in",
  "agent-options",
  "new-session-agent",
  "agent-sessions",
  "agent-settings",
  "agent-error",
] as const;
export type AgentScene = (typeof AGENT_STATES)[number];

export const AGENT_TITLES: Record<AgentScene, string> = {
  "agent-turn": "Another agent mid-turn: text, a thought, Read and Edit cards, its badge",
  "agent-plan": "Another agent's plan: five entries in three statuses",
  "agent-permission": "Another agent asks: Allow once, Allow always and Deny",
  "agent-sign-in": "Another agent asks to sign in, with two methods",
  "agent-options": "Another agent's modes and its options menu",
  "new-session-agent": "New session dialog with another agent chosen",
  "agent-sessions": "Listed sessions of another agent, and the resume panel",
  "agent-settings": "Settings → Agents: found, not found, custom, and a check",
  "agent-error": "Another agent ended with an error, its output shown",
};

const AGENT = DEMO_AGENTS[0].id;

const acp = (name: string, state: LiveSession["state"]): LiveSession => ({
  ...live(name, state, null, null),
  agentId: AGENT,
});

const ready = (
  name: string,
  features: ("agentModes" | "options" | "images")[] = [],
): AgentEvent => ({
  kind: "ready",
  agentSessionId: `demo-${name}`,
  model: "",
  permissionMode: "",
  cwd: dir(name),
  mcpServers: [],
  slashCommands: [],
  agent: { name: AGENT, version: "0.4.2" },
  features,
});

const prompt = (text: string): HostEntry => ({ kind: "userPrompt", text });

const tool = (id: string, name: string, input: unknown): AgentEvent => ({
  kind: "assistantMessage",
  messageId: `m-${id}`,
  blocks: [{ type: "toolUse", id, name, input }],
});

const done = (id: string, text: string): AgentEvent => ({
  kind: "toolResult",
  toolUseId: id,
  text,
  isError: false,
});

const RETRY = `${dir("alpha")}/src/retry.ts`;

const RETRY_EDIT = {
  title: `Edit ${RETRY}`,
  kind: "edit",
  file_path: RETRY,
  old_string: "export const delay = (attempt: number) => 200;",
  new_string: "export const delay = (attempt: number) => 200 * 2 ** attempt;",
};

const TURN = [
  ready("alpha"),
  prompt("Make the retry delay grow with each attempt."),
  {
    kind: "textDelta",
    messageId: "m-think",
    thinking: true,
    text: "The delay is fixed at 200 ms; doubling it per attempt needs the attempt count.",
  },
  tool("call-read", "Read", { title: `Read ${RETRY}`, kind: "read", file_path: RETRY }),
  done("call-read", "export const delay = (attempt: number) => 200;"),
  tool("call-edit", "Edit", RETRY_EDIT),
  done("call-edit", "Edited"),
  { kind: "textDelta", messageId: "m-reply", text: "The delay now doubles with each attempt, so" },
] satisfies (AgentEvent | HostEntry)[];

const entry = (content: string, status: PlanEntry["status"]): PlanEntry => ({
  content,
  priority: "medium",
  status,
});

const PLAN: AgentEvent = {
  kind: "plan",
  entries: [
    entry("Read the retry helper", "completed"),
    entry("Make the delay grow per attempt", "completed"),
    entry("Cap the delay at five seconds", "inProgress"),
    entry("Update the retry tests", "pending"),
    entry("Note the change in the changelog", "pending"),
  ],
};

const METHODS: AuthMethod[] = [
  { id: "demo-browser", name: "Sign in with a browser", description: null, terminal: false },
  {
    id: "demo-key",
    name: "Use a key from the keychain",
    description: "Reads the key the agent stored",
    terminal: false,
  },
];

const MODES = {
  current: "ask",
  modes: [
    { id: "ask", name: "Ask first", description: "Asks before each change" },
    { id: "code", name: "Write code", description: "Edits files without asking" },
    { id: "plan", name: "Plan only", description: null },
  ],
};

const OPTIONS: ConfigOption[] = [
  {
    type: "select",
    id: "depth",
    name: "Reasoning",
    description: "How long the agent thinks",
    category: null,
    current: "normal",
    values: [
      { value: "quick", name: "Quick", description: null },
      { value: "normal", name: "Normal", description: null },
      { value: "deep", name: "Deep", description: "Slower, more thorough" },
    ],
  },
  {
    type: "boolean",
    id: "tests",
    name: "Run tests after edits",
    description: null,
    category: null,
    current: true,
  },
];

const OUTPUT = [
  "beta-agent 0.4.2 starting",
  "reading settings from ~/.config/beta-agent",
  "error: the session file is damaged",
].join("\n");

const listed = (n: number, title: string, hours: number, now: number): SessionRow => ({
  id: `demo-listed-${n}`,
  parentId: null,
  title,
  cwd: dir("alpha"),
  gitBranch: null,
  updatedMs: now - hours * HOUR,
  userMessages: 0,
  childCount: 0,
  agent: AGENT,
  agentSessionId: `beta-session-${n}`,
  listed: true,
});

const one = (name: string): Layout => ({
  panes: [{ tabs: [chatTab(name)], active: chatTab(name) }],
  focus: 0,
});

type Base = Omit<DemoScene, "live" | "history" | "layout">;

export function agentScene(state: AgentScene, base: Base, now: number): DemoScene {
  const agents: AgentsFake = {
    list: DEMO_AGENTS.map((a) => ({ ...a })),
    methods: METHODS,
    modes: structuredClone(MODES),
    options: structuredClone(OPTIONS),
  };
  const chat = (
    name: string,
    liveState: LiveSession["state"],
    events: (AgentEvent | HostEntry)[],
  ): DemoScene => ({
    ...base,
    agents,
    live: [acp(name, liveState)],
    history: { [`demo-${name}`]: history(...events) },
    layout: one(name),
  });
  switch (state) {
    case "agent-turn":
      return chat("alpha", "running", TURN);
    case "agent-plan":
      return chat("alpha", "running", [...TURN.slice(0, 2), PLAN, ...TURN.slice(2, 5)]);
    case "agent-permission":
      return chat("alpha", "waiting", [
        ...TURN.slice(0, 5),
        {
          kind: "permissionRequest",
          requestId: "demo-perm-1",
          toolName: "Edit",
          input: RETRY_EDIT,
          canAllowAlways: true,
          canAllowOnce: true,
        },
      ]);
    case "agent-sign-in":
      return chat("alpha", "waiting", [{ kind: "authRequired", methods: METHODS }]);
    case "agent-options":
      return chat("alpha", "ready", [
        ready("alpha", ["agentModes", "options"]),
        { kind: "agentModes", configId: null, ...MODES },
        { kind: "configOptions", options: OPTIONS },
      ]);
    case "new-session-agent":
      return {
        ...base,
        agents,
        live: [],
        history: {},
        layout: EMPTY_LAYOUT,
        storage: { [AGENT_KEY]: AGENT },
      };
    case "agent-sessions":
      return {
        ...base,
        agents,
        sessions: [
          listed(1, "Tidy the retry helper", 1, now),
          listed(2, "Explain the release script", 5, now),
          listed(3, "Draft the config notes", 30, now),
          ...base.sessions,
        ],
        storage: {
          [COLLAPSE_DEFAULT_KEY]: "false",
          [COLLAPSED_KEY]: JSON.stringify(["beta", "gamma", "delta"]),
        },
        live: [],
        history: {},
        layout: EMPTY_LAYOUT,
      };
    case "agent-settings":
      return { ...base, agents, live: [], history: {}, layout: EMPTY_LAYOUT };
    case "agent-error":
      return chat("alpha", "running", [
        ...TURN.slice(0, 2),
        { kind: "error", message: "The agent exited (code 2)", output: OUTPUT },
      ]);
  }
}
