import type {
  AvailablePlugin,
  HealthResult,
  HealthSettings,
  Marketplace,
  McpLive,
  McpServer,
  McpServerDetails,
  Plugin,
  PluginDetails,
} from "../extensions/api";

/** What the manager's commands answer in a demo scene. Every value is made up. */
export type ExtScene = {
  folders: string[];
  installed: Plugin[];
  available: AvailablePlugin[];
  pluginDetails: Record<string, PluginDetails>;
  /** Plugin ids whose actions never finish, to show the busy state. */
  stuck: string[];
  marketplaces: Marketplace[];
  servers: McpServer[];
  serverDetails: Record<string, McpServerDetails>;
  health: HealthSettings;
  healthResults: HealthResult[];
  /** Servers each open session reports, by session key. */
  live: Record<string, McpLive[]>;
};

export const EMPTY_EXT: ExtScene = {
  folders: [],
  installed: [],
  available: [],
  pluginDetails: {},
  stuck: [],
  marketplaces: [],
  servers: [],
  serverDetails: {},
  health: { intervalMinutes: 0, commands: {} },
  healthResults: [],
  live: {},
};

const FOLDER = "/work/demo/alpha";

const plugin = (name: string, over: Partial<Plugin> = {}): Plugin => ({
  id: `${name}@${over.marketplace ?? "team-plugins"}`,
  name,
  marketplace: "team-plugins",
  version: "1.0.0",
  scope: "user",
  enabled: true,
  description: null,
  errors: [],
  update: null,
  projectPath: null,
  ...over,
});

const INSTALLED: Plugin[] = [
  plugin("code-review", {
    version: "1.4.0",
    description: "Reviews the changes on a branch and suggests fixes.",
  }),
  plugin("test-runner", {
    scope: "project",
    enabled: false,
    projectPath: FOLDER,
    description: "Runs the tests that cover the files you changed.",
  }),
  plugin("lint-rules", { scope: "local", projectPath: FOLDER, update: "2.1.0" }),
  plugin("broken-formatter", {
    errors: ["The plugin's manifest could not be read: the name is missing."],
  }),
  plugin("org-standards", { scope: "managed", marketplace: "org-plugins" }),
  plugin("slow-indexer", { description: "Builds a search index of the folder." }),
];

const offer = (name: string, over: Partial<AvailablePlugin> = {}): AvailablePlugin => ({
  id: `${name}@team-plugins`,
  name,
  marketplace: "team-plugins",
  version: "0.3.0",
  description: null,
  installed: false,
  cost: null,
  ...over,
});

const AVAILABLE: AvailablePlugin[] = [
  offer("code-review", { installed: true, version: "1.4.0" }),
  offer("release-notes", {
    description: "Drafts release notes from the merged changes.",
    cost: { everyTurn: 900, whenInvoked: 3200 },
  }),
  offer("api-docs", { description: "Writes reference pages for public functions." }),
  offer("db-migrations", { marketplace: "local-plugins", id: "db-migrations@local-plugins" }),
];

const DETAILS: Record<string, PluginDetails> = {
  "code-review@team-plugins": {
    alwaysOn: 1840,
    components: [
      { kind: "skill", name: "review-diff", tokens: 620 },
      { kind: "agent", name: "reviewer", tokens: 1220 },
      { kind: "command", name: "review", tokens: null },
      { kind: "hook", name: "pre-commit-check", tokens: null },
      { kind: "mcpServer", name: "review-tools", tokens: null },
    ],
  },
};

const MARKETPLACES: Marketplace[] = [
  {
    name: "team-plugins",
    source: "https://git.example.test/team/plugins.git",
    kind: "git",
    plugins: 12,
  },
  { name: "local-plugins", source: "/work/demo/plugins", kind: "directory", plugins: 3 },
  {
    name: "shared-list",
    source: "https://plugins.example.test/marketplace.json",
    kind: "url",
    plugins: null,
  },
  { name: "single-file", source: "/work/demo/market.json", kind: "file", plugins: 1 },
];

const server = (name: string, over: Partial<McpServer> = {}): McpServer => ({
  name,
  transport: "stdio",
  target: `node ${name}.js`,
  status: "connected",
  detail: null,
  scope: "user",
  readOnly: false,
  inKeychain: false,
  ...over,
});

// One server per badge: live, each check status, a failed health command, read-only owners.
const SERVERS: McpServer[] = [
  server("docs-search", {
    transport: "http",
    target: "https://docs.example.test/mcp",
    inKeychain: true,
  }),
  server("files", { scope: "project" }),
  server("issue-tracker", {
    transport: "http",
    target: "https://issues.example.test/mcp",
    status: "needsAuth",
  }),
  server("team-notes", { scope: "project", status: "needsApproval" }),
  server("build-cache", { scope: "local", status: "failed", detail: "exited with code 1" }),
  server("slow-start", { status: "pending" }),
  server("archive", { status: "disabled" }),
  server("untrusted-tools", { scope: "project", status: "notChecked" }),
  server("metrics", { status: "unknown" }),
  server("legacy-events", {
    transport: "sse",
    target: "https://events.example.test/sse",
    status: "unknown",
  }),
  server("plugin:code-review:review-tools", { scope: "plugin", readOnly: true }),
  server("org-directory", {
    transport: "http",
    target: "https://directory.example.test/mcp",
    scope: "managed",
    readOnly: true,
  }),
];

const SERVER_DETAILS: Record<string, McpServerDetails> = {
  "docs-search": {
    name: "docs-search",
    scope: "user",
    transport: "http",
    command: null,
    args: [],
    url: "https://docs.example.test/mcp",
    envNames: [],
    headerNames: ["Authorization", "X-Team"],
    inKeychain: true,
    status: "connected",
    readOnly: false,
  },
  files: {
    name: "files",
    scope: "project",
    transport: "stdio",
    command: "node",
    args: ["files.js", "--root", FOLDER, "--token=•••"],
    url: null,
    envNames: ["FILES_API_KEY", "FILES_REGION"],
    headerNames: [],
    inKeychain: false,
    status: "connected",
    readOnly: false,
  },
};

const liveRow = (name: string, status: McpLive["status"]): McpLive => ({
  name,
  status,
  source: null,
  scope: "user",
  error: null,
  toolCount: 4,
  serverVersion: "1.0.0",
});

/** The manager with every state the demo scenes show; `now` dates the health result. */
export function managerScene(now: number): ExtScene {
  return {
    folders: [FOLDER, "/work/demo/beta"],
    installed: INSTALLED.map((p) => ({ ...p })),
    available: AVAILABLE,
    pluginDetails: DETAILS,
    stuck: ["slow-indexer@team-plugins"],
    marketplaces: MARKETPLACES,
    servers: SERVERS,
    serverDetails: SERVER_DETAILS,
    health: {
      intervalMinutes: 15,
      commands: { metrics: { program: "/work/demo/bin/check-metrics", args: ["--quick"] } },
    },
    healthResults: [
      {
        server: "metrics",
        healthy: false,
        line: "2 of 3 checks failed",
        ranAtMs: now - 2 * 60_000,
      },
    ],
    live: { "demo-alpha": [liveRow("docs-search", "connected")] },
  };
}
