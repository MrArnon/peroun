import type { ConfigItem, ItemKind, Level } from "../config/types";
import { dir } from "./parts";

export const ALPHA = dir("alpha");
export const BETA_PROJECT = dir("beta-project");
const HOME = "/home/demo/.agent";
const MANAGED = "/etc/demo-agent";
// Obviously fake; the view and the diffs show them masked.
export const FAKE_TOKEN = "demo-not-a-real-token-0000";
export const FAKE_KEY = "demo-not-a-real-key-0000";
// The only names the key move is offered for; an identifier, shown in code style.
export const KEY_NAME = "ANTHROPIC_API_KEY";
export const PLUGIN = "demo-tools@demo-market";

/** One configuration file the demo's core knows, with its text when it is a settings file. */
export type DemoItem = Omit<ConfigItem, "description" | "problem" | "readOnly" | "shadowedBy"> &
  Partial<Pick<ConfigItem, "description" | "problem" | "readOnly" | "shadowedBy">> & {
    folder: string | null;
    text: string;
  };

/** A hook turned off: kept out of its file so it can be put back. */
export type OffHook = {
  itemId: string;
  event: string;
  matcher: string | null;
  command: string;
  timeout: number | null;
};

const json = (value: unknown) => `${JSON.stringify(value, null, 2)}\n`;
const group = (matcher: string | null, command: string, timeout?: number) => ({
  ...(matcher === null ? {} : { matcher }),
  hooks: [{ type: "command", command, ...(timeout === undefined ? {} : { timeout }) }],
});

const at = (
  id: string,
  level: Level,
  kind: ItemKind,
  path: string,
  folder: string | null,
  text = "",
  over: Partial<DemoItem> = {},
): DemoItem => ({
  id,
  level,
  kind,
  name: path.slice(path.lastIndexOf("/") + 1),
  path,
  folder,
  text,
  ...over,
});

export const INSTRUCTIONS_PATH = `${ALPHA}/INSTRUCTIONS.md`;
export const INSTRUCTIONS_TEXT = [
  "# Working in alpha",
  "",
  "- Run `npm test` before you say a change is done.",
  "- Keep the retry helper free of timers; the tests fake the clock.",
  "- Ask before you add a dependency.",
  "",
  "Style: @docs/style.md, releases: @docs/release-checklist.md, shared: @/work/demo/shared/notes.md",
  "",
].join("\n");

const MANAGED_SETTINGS = json({
  permissions: { deny: ["WebFetch"] },
  cleanupPeriodDays: 30,
  hooks: { PreToolUse: [group("Bash", `${MANAGED}/audit-command.sh`)] },
});
const userSettings = (key: boolean) =>
  json({
    model: "demo-medium",
    permissions: { allow: ["Bash(npm test)", "Read(docs/**)"] },
    env: {
      DEMO_API_TOKEN: FAKE_TOKEN,
      DEMO_REGION: "eu-demo-1",
      ...(key ? { [KEY_NAME]: FAKE_KEY } : {}),
    },
    outputStyle: "terse",
    disableAllHooks: true,
    hooks: { SessionStart: [group("startup", "echo demo session started")] },
  });
const ALPHA_SETTINGS = json({
  model: "demo-large",
  permissions: { allow: ["Bash(npm run lint)"], deny: ["Read(.env)"] },
  statusLine: { type: "command", command: "./scripts/status.sh" },
  disableAllHooks: false,
  hooks: { PreToolUse: [group("Bash", "./scripts/check-command.sh", 10)] },
});
const ALPHA_LOCAL = json({ env: { DEMO_LOG_LEVEL: "debug" } });
const BETA_SETTINGS = json({ permissions: { allow: ["Bash(make test)"] } });

const AGENTS = `${ALPHA}/.agent`;
const md = (title: string) => `---\ndescription: ${title}\n---\n${title}.\n`;

const KEYS_TEXT = json([{ context: "Chat", bindings: { "ctrl+d": "demo:clear" } }]);
const IMPORTED = "Imported notes.\n";

/** Every file of the demo's configuration, for alpha/, beta-project/ and the user. */
export const demoItems = ({ key = false } = {}): DemoItem[] => [
  at(
    "demo-cfg-1",
    "managed",
    "settings",
    `${MANAGED}/managed-settings.json`,
    null,
    MANAGED_SETTINGS,
    {
      readOnly: "Managed settings are read-only",
    },
  ),
  at("demo-cfg-2", "user", "settings", `${HOME}/settings.json`, null, userSettings(key)),
  at("demo-cfg-3", "user", "instructions", `${HOME}/INSTRUCTIONS.md`, null, "# Everywhere\n"),
  at("demo-cfg-4", "user", "agent", `${HOME}/agents/reviewer.md`, null, md("Reviews a change"), {
    description: "Reviews a change for missing tests",
    shadowedBy: "project",
  }),
  at("demo-cfg-5", "user", "command", `${HOME}/commands/summary.md`, null, md("Summary"), {
    description: "Summarises the day's commits",
  }),
  at("demo-cfg-6", "user", "skill", `${HOME}/skills/changelog/SKILL.md`, null, md("Changelog"), {
    name: "changelog",
    description: "Writes a changelog entry from the staged diff",
  }),
  at("demo-cfg-8", "user", "skillFile", `${HOME}/skills/changelog/template.md`, null, IMPORTED, {
    parent: "demo-cfg-6",
  }),
  at("demo-cfg-9", "user", "skillFile", `${HOME}/skills/changelog/collect.sh`, null, "", {
    parent: "demo-cfg-6",
  }),
  at("demo-cfg-16", "user", "keybindings", `${HOME}/keybindings.json`, null, KEYS_TEXT),
  at("demo-cfg-7", "user", "outputStyle", `${HOME}/output-styles/terse.md`, null, md("Terse"), {
    description: "Short answers without a preamble",
  }),
  at("demo-cfg-10", "local", "settings", `${AGENTS}/settings.local.json`, ALPHA, ALPHA_LOCAL),
  at("demo-cfg-11", "project", "settings", `${AGENTS}/settings.json`, ALPHA, ALPHA_SETTINGS),
  at("demo-cfg-12", "project", "instructions", INSTRUCTIONS_PATH, ALPHA, INSTRUCTIONS_TEXT),
  at("demo-cfg-30", "project", "instructions", `${ALPHA}/docs/style.md`, ALPHA, IMPORTED, {
    parent: "demo-cfg-12",
    importSpec: "@docs/style.md",
  }),
  at("demo-cfg-31", "project", "instructions", `${ALPHA}/docs/release-checklist.md`, ALPHA, "", {
    parent: "demo-cfg-12",
    importSpec: "@docs/release-checklist.md",
    problem: "Not found; the agent skips it",
  }),
  at("imp-1", "project", "instructions", "/work/demo/shared/notes.md", ALPHA, "", {
    parent: "demo-cfg-12",
    importSpec: "@/work/demo/shared/notes.md",
    readOnly: "Outside the agent's folders; open it from the file tree",
  }),
  at("demo-cfg-13", "project", "memory", `${HOME}/projects/alpha/memory/notes.md`, ALPHA, ""),
  at("demo-cfg-14", "project", "agent", `${AGENTS}/agents/reviewer.md`, ALPHA, md("Reviews"), {
    description: "Reviews a change against the alpha guide",
  }),
  at("demo-cfg-15", "project", "command", `${AGENTS}/commands/release-notes.md`, ALPHA, "", {
    problem: "The front matter does not parse: line 3 needs a colon after its key",
  }),
  at(
    "demo-cfg-20",
    "project",
    "settings",
    `${BETA_PROJECT}/.agent/settings.json`,
    BETA_PROJECT,
    BETA_SETTINGS,
  ),
];

export const demoOff = (): OffHook[] => [
  {
    itemId: "demo-cfg-11",
    event: "PostToolUse",
    matcher: "Edit|Write",
    command: "npm run lint --silent",
    timeout: null,
  },
];
