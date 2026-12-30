import type { AgentEvent, AuthMethod, AuthStatus } from "../agent-types";
import type {
  AgentInfo,
  BranchList,
  ChangeList,
  DiffLine,
  FileDiff,
  FolderState,
  GitStep,
  RepoState,
  SessionRow,
  StatusEntry,
} from "../api";
import type { EditorFake } from "./fakeEditor";
import type { DemoFile } from "./fakeViewer";
import { dir, HOUR } from "./parts";

const entry = (path: string, over: Partial<StatusEntry>): StatusEntry => ({
  path,
  oldPath: null,
  staged: null,
  unstaged: null,
  untracked: false,
  ignored: false,
  conflicted: false,
  ...over,
});

export const PLAN = [
  "# Move the export job to the worker",
  "",
  "1. Add a `queueExport` call where the page starts an export now.",
  "2. Run the export in the worker and save the file to the reports folder.",
  "3. Show the file's link in the page once the worker is done.",
  "4. Keep the old path behind a setting for one release.",
].join("\n");

export const PLAN_FEEDBACK = "Split step 2 in two: the run, then the save.";

export const PLUGIN_SERVER = "plugin:notes-kit:search";

const QUARRY = dir("quarry");
const inQuarry = (rel: string) => `${QUARRY}/${rel}`;

const PARSE_HEAD = [
  "export function parseRow(line: string) {",
  '  const cells = line.split(",");',
  "  return cells.map((c) => c.trim());",
  "}",
  "",
].join("\n");
const PARSE_INDEX = PARSE_HEAD.replace('split(",")', "split(/,|;/)");
const PARSE_NOW = PARSE_INDEX.replace(
  "  return cells.map((c) => c.trim());",
  '  return cells.map((c) => c.trim()).filter((c) => c !== "");',
);

const FORMAT_HEAD = [
  "export function formatTotal(total: number) {",
  "  return total.toFixed(2);",
  "}",
  "",
  "export function formatDate(at: Date) {",
  "  return at.toISOString().slice(0, 10);",
  "}",
  "",
].join("\n");
const FORMAT_NOW = FORMAT_HEAD.replace("toFixed(2)", 'toLocaleString("en", { style: "decimal" })')
  .replace("slice(0, 10)", "slice(0, 16)")
  .concat('export const EMPTY = "-";\n');

const QUARRY_FILES: DemoFile[] = [
  {
    path: inQuarry("src/parse.ts"),
    kind: "code",
    language: "ts",
    source: { text: PARSE_NOW },
    head: PARSE_HEAD,
  },
  {
    path: inQuarry("src/format.ts"),
    kind: "code",
    language: "ts",
    source: { text: FORMAT_NOW },
    head: FORMAT_HEAD,
  },
  {
    path: inQuarry("notes/todo.md"),
    kind: "markdown",
    language: "md",
    source: { text: "# Fake list\n\n- check the totals\n" },
    untracked: true,
  },
];

export const QUARRY_TREE = [
  "notes/",
  "notes/todo.md",
  "src/",
  "src/format.ts",
  "src/parse.ts",
  "README.md",
  "package.json",
];

/** A new copy each time: the fake's steps change the status it holds. */
export const quarryEditor = (): EditorFake => ({
  viewer: { root: QUARRY, files: QUARRY_FILES, picks: [] },
  tree: [...QUARRY_TREE],
  status: {
    repo: true,
    branch: "main",
    truncated: false,
    entries: [
      entry("src/parse.ts", { staged: "modified", unstaged: "modified" }),
      entry("src/format.ts", { unstaged: "modified" }),
      entry("notes/todo.md", { untracked: true }),
    ],
  },
  staged: { "src/parse.ts": [PARSE_HEAD, PARSE_INDEX] },
  search: { files: [], matches: 0, capped: false, timedOut: false, error: null },
  languages: [],
  folders: [],
});

export const QUARRY_CHANGES: ChangeList = {
  repo: true,
  files: [
    {
      path: "src/parse.ts",
      oldPath: null,
      status: "modified",
      additions: 2,
      deletions: 2,
      binary: false,
    },
    {
      path: "src/format.ts",
      oldPath: null,
      status: "modified",
      additions: 3,
      deletions: 2,
      binary: false,
    },
    {
      path: "notes/todo.md",
      oldPath: null,
      status: "untracked",
      additions: 3,
      deletions: 0,
      binary: false,
    },
  ],
  ignored: [],
  truncated: false,
};

export const repoState = (over: Partial<RepoState> = {}): RepoState => ({
  repo: true,
  branch: "main",
  head: "0a1b2c3",
  unborn: false,
  upstream: "origin/main",
  ahead: 0,
  behind: 0,
  remotes: ["origin"],
  operation: null,
  lastMessage: "Read rows split by commas\n\nFake body of the last commit.",
  mergeMessage: null,
  ...over,
});

export const BRANCHES: BranchList = {
  branches: [
    { name: "main", current: true, upstream: "origin/main", remote: false },
    { name: "demo/totals", current: false, upstream: "origin/demo/totals", remote: false },
    { name: "demo/dates", current: false, upstream: null, remote: false },
    { name: "origin/demo/import", current: false, upstream: null, remote: true },
  ],
  truncated: false,
};

export const COMMIT_MESSAGE = "Read rows split by semicolons too";

export const HOOK_OUTPUT = [
  "fake-lint: checking 2 files",
  "src/parse.ts:3:10  a line is longer than 80 characters",
  "src/parse.ts:3:42  prefer a named function here",
  "fake-lint: 2 problems",
].join("\n");

export const HOOK_FAILED: GitStep = {
  kind: "failed",
  code: "hook",
  reason: "The pre-commit hook stopped the commit",
  hook: "pre-commit",
  output: HOOK_OUTPUT,
};

const LONG_LINE = `INSERT INTO fake_rates (day, currency, rate, source, note) VALUES ${Array.from(
  { length: 6 },
  (_, i) => `('2026-01-0${i + 1}', 'DEMO', 1.0${i}, 'made-up feed', 'synthetic row ${i + 1}')`,
).join(", ")};`;

export const WIDE_PATH = "scripts/seed-rates.sql";

export const WIDE_CHANGES: ChangeList = {
  repo: true,
  files: [
    {
      path: WIDE_PATH,
      oldPath: null,
      status: "untracked",
      additions: 4,
      deletions: 0,
      binary: false,
    },
  ],
  ignored: [],
  truncated: false,
};

const added = (rows: string[]): DiffLine[] =>
  rows.map((text, i) => ({ op: "+", text, oldNo: null, newNo: i + 1 }));

const WIDE_ROWS = ["-- Fake rates for the demo only", "BEGIN;", LONG_LINE, "COMMIT;"];

export const WIDE_DIFFS: Record<string, FileDiff> = {
  [WIDE_PATH]: {
    path: WIDE_PATH,
    status: "untracked",
    binary: false,
    tooLarge: false,
    hunks: [
      {
        id: "00000000000000a1",
        oldStart: 0,
        oldLines: 0,
        newStart: 1,
        newLines: WIDE_ROWS.length,
        header: `@@ -0,0 +1,${WIDE_ROWS.length} @@`,
        lines: added(WIDE_ROWS),
      },
    ],
  },
};

export const SHELL_TEXT = [
  "\x1b[32myou@demo\x1b[0m \x1b[34mgranite\x1b[0m % ls\r\n",
  "\x1b[34mnotes\x1b[0m  \x1b[34msrc\x1b[0m  README.md  \x1b[31mbuild.log\x1b[0m\r\n",
  "\x1b[32myou@demo\x1b[0m \x1b[34mgranite\x1b[0m % ",
].join("");

export const DROPPED = [
  dir("granite/notes/meeting notes.md"),
  dir("granite/assets/logo final.png"),
];

export const FILES_TREE = [
  "docs/",
  "docs/guide.md",
  "src/",
  "src/report.ts",
  "src/report.test.ts",
  "README.md",
];

export const BAD_NAME = "notes/today.md";

const AGENT = (id: string, command: string): AgentInfo => ({
  id,
  name: command,
  command,
  found: `/usr/local/bin/${id}`,
  chosen: null,
  hint: null,
  licence: "Apache-2.0",
  custom: false,
  consented: true,
});

export const SIGN_IN_AGENTS: AgentInfo[] = [
  AGENT("beta-agent", "beta-agent"),
  AGENT("gamma-agent", "gamma-agent"),
  AGENT("delta-agent", "delta-agent"),
  AGENT("epsilon-agent", "epsilon-agent"),
  AGENT("zeta-agent", "zeta-agent"),
];

export const signInStates = (account: string): Record<string, AuthStatus> => ({
  "beta-agent": { state: "authenticated", account },
  "gamma-agent": { state: "unauthenticated", account: null },
  "delta-agent": { state: "notRequired", account: null },
  "zeta-agent": { state: "unknown", account: null },
});

export const SIGN_IN_METHODS: AuthMethod[] = [
  { id: "demo-browser", name: "Sign in with a browser", description: null, terminal: false },
  {
    id: "demo-terminal",
    name: "Sign in with the agent's command",
    description: "Runs the agent's own sign-in in a terminal",
    terminal: true,
  },
];

const LINKS_ROOT = dir("atlas");
export const DOTTED = "reports/2026-01-01..2026-01-02.record.md";
export const LINK_FILES = [
  `${LINKS_ROOT}/notes/weekly.md`,
  `${LINKS_ROOT}/reports/summary.md`,
  `${LINKS_ROOT}/${DOTTED}`,
];
export const LINK_REPLY = [
  "I wrote [the weekly notes](notes/weekly.md) and saved the totals to",
  `file://${LINKS_ROOT}/reports/summary.md. The day's record is ${DOTTED}.`,
].join(" ");

export const LINK_VIEWER: DemoFile[] = LINK_FILES.map((path) => ({
  path,
  kind: "markdown",
  language: "md",
  source: { text: `# Fake ${path.split("/").pop()}\n\nNumbers made up for the demo.\n` },
}));

const row = (
  id: string,
  title: string,
  cwd: string | null,
  hoursAgo: number,
  now: number,
): SessionRow => ({
  id,
  parentId: null,
  title,
  cwd,
  projectCwd: cwd,
  gitBranch: cwd ? "main" : null,
  updatedMs: now - hoursAgo * HOUR,
  userMessages: 3,
  childCount: 0,
});

export const otherSessions = (now: number): SessionRow[] => [
  row("o1", "Add a retry to the sync job", dir("alpha"), 1, now),
  row("o2", "Rename the settings keys", dir("beta"), 4, now),
  row("o3", "Try the new parser", "/tmp/demo-scratch", 6, now),
  row("o4", "Old import run", "/work/gone/old-import", 30, now),
  row("o5", "Quick question", null, 40, now),
  row("o6", "Explain the build cache", "/mnt/demo-elsewhere/cache", 50, now),
  row("o7", "Split the settings page", dir("beta"), 70, now),
];

export const OTHER_STATES: Record<string, FolderState> = {
  [dir("alpha")]: "known",
  [dir("beta")]: "known",
  "/tmp/demo-scratch": "temporary",
  "/work/gone/old-import": "gone",
  "/mnt/demo-elsewhere/cache": "elsewhere",
};

export const fourPanes = ["north", "east", "south", "west"];

export const reply = (id: string, text: string): AgentEvent => ({
  kind: "assistantMessage",
  messageId: id,
  blocks: [{ type: "text", text }],
});
