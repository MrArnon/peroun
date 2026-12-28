import type {
  ConfigItem,
  DeletedFile,
  HookRow,
  OtherAgents,
  OtherText,
  PluginItems,
} from "../config/types";
import { ALPHA, PLUGIN } from "./configData";

const HOME = "/home/demo/.agent";
const PLUGIN_DIR = `${HOME}/plugins/cache/demo-market/demo-tools/1.2.0`;
const PLUGIN_LINE = `Part of plugin \`${PLUGIN}\`; change it through the plugin`;
const STAMP = Date.UTC(2026, 11, 26, 9, 30);
const DAY = 86_400_000;

const pluginItem = (n: number, kind: ConfigItem["kind"], file: string, description: string) => ({
  id: `plg-${n}`,
  level: "user" as const,
  kind,
  name: `demo-tools:${file.slice(file.lastIndexOf("/") + 1, -3)}`,
  path: `${PLUGIN_DIR}/${file}`,
  description,
  problem: null,
  readOnly: PLUGIN_LINE,
  shadowedBy: null,
  plugin: PLUGIN,
  parent: null,
  importSpec: null,
});

const PLUGIN_HOOK: HookRow = {
  id: "plg-3/PostToolUse-0-0",
  level: "user",
  event: "PostToolUse",
  matcher: "Write",
  type: "command",
  command: "$PLUGIN_DIR/scripts/format-check.sh",
  commandHidden: false,
  timeout: 20,
  on: true,
  editable: false,
  runnable: false,
  plugin: PLUGIN,
};

/** What the demo plugin brings: an agent, a command and a hook, all read-only. */
export const demoPlugins = (): PluginItems => ({
  items: [
    pluginItem(1, "agent", "agents/linter.md", "Checks a change against the lint rules"),
    pluginItem(2, "command", "commands/tidy.md", "Tidies the imports of the open file"),
  ],
  hooks: [PLUGIN_HOOK],
  status: null,
});

const WRITER_TEXT = [
  'model = "demo-small"',
  'approval = "ask"',
  `api_key = "\u2022\u2022\u2022"`,
  "",
  "[tools]",
  'shell = "/bin/sh"',
  "",
].join("\n");

/** Two other agents, one with a user file whose secret-looking value comes masked. */
export const demoOthers = (): OtherAgents => ({
  agents: [
    {
      id: "demo-writer",
      installed: true,
      note: null,
      files: [
        {
          id: "oth-1",
          level: "user",
          label: "config.toml",
          path: "/home/demo/.demo-writer/config.toml",
          exists: true,
          bytes: 96,
          problem: null,
        },
        {
          id: "oth-2",
          level: "project",
          label: "AGENTS.md",
          path: `${ALPHA}/AGENTS.md`,
          exists: false,
          bytes: null,
          problem: null,
        },
      ],
    },
    {
      id: "demo-helper",
      installed: false,
      note: null,
      files: [
        {
          id: "oth-3",
          level: "user",
          label: "settings.json",
          path: "/home/demo/.demo-helper/settings.json",
          exists: true,
          bytes: 58,
          problem: null,
        },
      ],
    },
  ],
});

export const OTHER_TEXTS: Record<string, OtherText> = {
  "oth-1": { text: WRITER_TEXT, masked: 1, cut: false },
  "oth-3": { text: '{\n  "theme": "demo-dark",\n  "telemetry": false\n}\n', masked: 0, cut: false },
};

/** A deleted file, with the text each of its backups holds. */
export type DemoDeleted = DeletedFile & { texts: Record<string, string>; folder: string | null };

const md = (title: string, body: string) => `---\ndescription: ${title}\n---\n${body}\n`;

export const demoDeleted = (): DemoDeleted[] => [
  {
    id: "del-1",
    level: "project",
    kind: "command",
    label: "deploy-notes.md (Project)",
    path: `${ALPHA}/.agent/commands/deploy-notes.md`,
    folder: ALPHA,
    backups: [
      { id: "del-1-b2", ms: STAMP - DAY, bytes: 214 },
      { id: "del-1-b1", ms: STAMP - 3 * DAY, bytes: 180 },
    ],
    texts: {
      "del-1-b2": md("Drafts deploy notes", "List the merged changes since the last tag."),
      "del-1-b1": md("Drafts deploy notes", "List the merged changes."),
    },
  },
  {
    id: "del-2",
    level: "user",
    kind: "agent",
    label: "old-reviewer.md (User)",
    path: `${HOME}/agents/old-reviewer.md`,
    folder: null,
    backups: [{ id: "del-2-b1", ms: STAMP - 2 * DAY, bytes: 162 }],
    texts: { "del-2-b1": md("Reviews a change", "Look for missing tests first.") },
  },
];
