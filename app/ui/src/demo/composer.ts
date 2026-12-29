import type { AgentEvent, Attachment, SentImage, TaskInfo } from "../agent-types";
import type {
  AgentHistoryEntry,
  ChangeList,
  FileDiff,
  FileMatch,
  HostEntry,
  LiveSession,
  RewindAnswer,
} from "../api";
import { META_KEY } from "../workspace/session-menu/marks";
import type { ComposerFake } from "./fakeComposer";
import { chatTab, dir, history, live, ready } from "./parts";
import type { DemoScene } from "./scenes";

/** Where the sidebar keeps its session filter. */
const FILTER_KEY = "peroun.sessionFilter";

/** Scenes of the message box, the chat's message actions, tasks, changes and session marks. */
export const COMPOSER_STATES = [
  "attachments",
  "image-preview",
  "mention-picker",
  "mode-cycle",
  "queue",
  "message-actions",
  "message-actions-running",
  "rewind",
  "tasks",
  "changes",
  "session-marks",
  "session-filter",
  "rename-dialog",
  "terminal-tab",
  "fork-tab",
] as const;
export type ComposerState = (typeof COMPOSER_STATES)[number];

export const COMPOSER_TITLES: Record<ComposerState, string> = {
  attachments: "Message box: image, folder and file chips, a refusal and the drop outline",
  "image-preview": "Preview of an attached 1600×900 image",
  "mention-picker": "Mention picker with folders, files and the More match line",
  "mode-cycle": "Shift+Tab moved the mode to Plan, with its announcement",
  queue: "Three queued messages, one in edit, and a paused queue",
  "message-actions": "A sent message with chips and its actions menu open",
  "message-actions-running": "Message actions of a running session, disabled with the reason",
  rewind: "After Rewind files to here: the notice of the rewound files",
  tasks: "Tasks strip and panel: shell, subagent, finished and failed",
  changes: "Changes tab: statuses, ignored and outside files, word marks, hidden characters",
  "session-marks": "Pinned group, a renamed and an unread session, the row menu open",
  "session-filter": "Archived sessions shown, with the filter menu open",
  "rename-dialog": "Rename session dialog",
  "terminal-tab": "Shell terminal tab in a session's folder",
  "fork-tab": "A fork in a new tab, with the message in its box",
};

const ids = (n: number) => `00000000-0000-4000-8000-${String(n).padStart(12, "0")}`;

// A drawn picture stands in for an image the core would have read.
function picture(width: number, height: number, label: string, hue: number): string {
  const svg = `<svg xmlns="http://www.w3.org/2000/svg" width="${width}" height="${height}" viewBox="0 0 ${width} ${height}"><defs><linearGradient id="g" x2="1" y2="1"><stop offset="0" stop-color="hsl(${hue} 60% 55%)"/><stop offset="1" stop-color="hsl(${hue + 40} 55% 30%)"/></linearGradient></defs><rect width="100%" height="100%" fill="url(#g)"/><rect x="8%" y="12%" width="84%" height="14%" rx="12" fill="hsl(0 0% 100% / 0.85)"/><rect x="8%" y="34%" width="40%" height="44%" rx="12" fill="hsl(0 0% 100% / 0.6)"/><rect x="52%" y="34%" width="40%" height="44%" rx="12" fill="hsl(0 0% 100% / 0.4)"/><text x="50%" y="92%" font-family="sans-serif" font-size="${Math.round(height / 18)}" text-anchor="middle" fill="hsl(0 0% 100%)">${label}</text></svg>`;
  return `data:image/svg+xml;charset=utf-8,${encodeURIComponent(svg)}`;
}

const image = (id: string, name: string, bytes: number, w: number, h: number, hue: number) =>
  ({
    id,
    kind: "image",
    name,
    path: null,
    mediaType: name.endsWith(".webp") ? "image/webp" : "image/png",
    bytes,
    width: w,
    height: h,
    previewDataUrl: picture(w, h, `${w} × ${h}`, hue),
  }) satisfies Attachment;

const path = (id: string, kind: "file" | "folder", at: string): Attachment => ({
  id,
  kind,
  name: at.split("/").pop() ?? at,
  path: at,
  mediaType: null,
  bytes: kind === "file" ? 182_400 : 0,
  width: null,
  height: null,
  previewDataUrl: null,
});

export const LONG_FILE =
  "quarterly-figures-final-version-reviewed-by-the-whole-group-2026-12-24-draft-3.pdf";

export const ATTACHED = (cwd: string): Attachment[] => [
  image("demo-att-1", "login-form-screenshot.png", 248_000, 1600, 900, 220),
  image("demo-att-2", "flow-diagram.webp", 86_000, 640, 480, 150),
  path("demo-att-3", "folder", `${cwd}/src/components`),
  path("demo-att-4", "file", `${cwd}/docs/${LONG_FILE}`),
];

/** What the core says of a name it will not put in a prompt. */
export const REFUSED = "This file name cannot be attached.";

const MENTION_FILES: FileMatch[] = [
  { path: "src", kind: "folder" },
  { path: "src/components", kind: "folder" },
  { path: "src/components/forms", kind: "folder" },
  { path: "src/components/forms/LoginForm.tsx", kind: "file" },
  { path: "src/components/forms/LoginForm.test.tsx", kind: "file" },
  { path: "src/components/Header.tsx", kind: "file" },
  { path: "src/config.ts", kind: "file" },
  { path: "src/session store/cache.ts", kind: "file" },
  { path: "src/sync/retry.ts", kind: "file" },
  { path: "docs/src-layout.md", kind: "file" },
];

export const attachScene = (name: string): ComposerFake => ({
  picks: [ATTACHED(dir(name)), REFUSED],
  files: { files: MENTION_FILES, truncated: true, repo: true },
});

const reply = (id: string, text: string): AgentEvent => ({
  kind: "assistantMessage",
  messageId: id,
  blocks: [{ type: "text", text }],
});

const turnEnd: AgentEvent = { kind: "turnEnd", isError: false, durationMs: 2400 };

const sent = (n: number, text: string, images?: SentImage[]): HostEntry => ({
  kind: "userPrompt",
  text,
  uuid: ids(n),
  ...(images ? { images } : {}),
});

const edit = (id: string, name: string, file: string, input: Record<string, unknown>) => ({
  type: "toolUse" as const,
  id,
  name,
  input: { file_path: file, ...input },
});

/** A finished turn that wrote and edited files in `name`'s folder. */
export const editedHistory = (name: string) => {
  const at = (f: string) => `${dir(name)}/${f}`;
  return history(
    ready(name),
    sent(1, "Add an export button to the report page, with a test."),
    {
      kind: "assistantMessage",
      messageId: `${name}-a1`,
      blocks: [
        { type: "text", text: "I'll add the button, its handler and a test." },
        edit(`${name}-t1`, "Edit", at("src/export.ts"), { old_string: "a", new_string: "b" }),
        edit(`${name}-t2`, "Write", at("src/export.test.ts"), { content: "test" }),
        edit(`${name}-t3`, "Write", at("docs/guide.md"), { content: "guide" }),
        edit(`${name}-t4`, "Write", at("assets/export-icon.png"), { content: "png" }),
        edit(`${name}-t5`, "Write", at(".env.local"), { content: "DEMO=1" }),
        edit(`${name}-t6`, "Edit", "/work/shared/notes.md", { old_string: "a", new_string: "b" }),
      ],
    },
    ...[1, 2, 3, 4, 5, 6].map(
      (n): AgentEvent => ({
        kind: "toolResult",
        toolUseId: `${name}-t${n}`,
        text: "Updated 1 file",
        isError: false,
      }),
    ),
    reply(`${name}-a2`, "The button is in place and the new test passes."),
    turnEnd,
    sent(2, "Why did you move the guide?"),
    reply(`${name}-a3`, "The old name no longer matched the page it describes."),
    turnEnd,
  );
};

const task = (t: Partial<TaskInfo> & Pick<TaskInfo, "taskId" | "status" | "description">) =>
  ({
    kind: "task",
    task: {
      kind: "shell",
      subagentType: null,
      toolUseId: null,
      backgrounded: true,
      lastToolName: null,
      summary: null,
      tokens: null,
      toolUses: null,
      durationMs: null,
      typeWord: null,
      workflowName: null,
      ambient: false,
      parentTaskId: null,
      ...t,
    },
  }) satisfies AgentEvent;

const FAILED_SUMMARY = [
  "3 of 214 checks failed in the export suite.",
  "export.test.ts: the file name of the saved report has no date when the locale is unset.",
  "export.test.ts: the button stays enabled while an export is already running.",
  "retry.test.ts: the third retry waits 800 ms instead of 1600 ms.",
  "Run the suite again with the verbose reporter for the full output.",
].join("\n");

export const tasksHistory = (name: string) =>
  history(
    ready(name),
    sent(1, "Run the slow checks in the background and review the export code meanwhile."),
    reply(`${name}-a1`, "Starting the checks, then a reviewer for the export code."),
    task({ taskId: "demo-task-1", status: "running", description: "Run the full check suite" }),
    task({
      taskId: "demo-task-2",
      status: "running",
      description: "Review the export module",
      kind: "subagent",
      subagentType: "code-reviewer",
      tokens: 18_400,
      toolUses: 12,
      durationMs: 94_000,
    }),
    task({
      taskId: "demo-task-3",
      status: "completed",
      description: "Build the documentation site",
      durationMs: 41_000,
      summary: "Built 38 pages into site/ with no warnings.",
    }),
    task({
      taskId: "demo-task-4",
      status: "failed",
      description: "Run the export tests on every locale in the support list",
      durationMs: 212_000,
      summary: FAILED_SUMMARY,
    }),
  );

export const CHANGES: ChangeList = {
  repo: true,
  files: [
    {
      path: "src/export.ts",
      oldPath: null,
      status: "modified",
      additions: 6,
      deletions: 3,
      binary: false,
    },
    {
      path: "src/export.test.ts",
      oldPath: null,
      status: "added",
      additions: 24,
      deletions: 0,
      binary: false,
    },
    {
      path: "docs/guide.md",
      oldPath: "docs/old-guide.md",
      status: "renamed",
      additions: 2,
      deletions: 1,
      binary: false,
    },
    {
      path: "assets/export-icon.png",
      oldPath: null,
      status: "untracked",
      additions: null,
      deletions: null,
      binary: true,
    },
  ],
  ignored: [".env.local"],
  truncated: false,
};

type Op = " " | "-" | "+";

// Line numbers follow the ops, as git counts them.
function lines(start: number, rows: [Op, string][]) {
  let old = start;
  let now = start;
  return rows.map(([op, text]) => ({
    op,
    text,
    oldNo: op === "+" ? null : old++,
    newNo: op === "-" ? null : now++,
  }));
}

export const DIFFS: Record<string, FileDiff> = {
  "src/export.ts": {
    path: "src/export.ts",
    status: "modified",
    binary: false,
    tooLarge: false,
    hunks: [
      {
        id: "0000000000000001",
        oldStart: 12,
        oldLines: 9,
        newStart: 12,
        newLines: 12,
        header: "@@ -12,9 +12,12 @@ export function exportReport(report: Report) {",
        lines: lines(12, [
          [" ", "export function exportReport(report: Report) {"],
          ["-", '  const name = join("report", report.id) + ".csv";'],
          ["+", '  const name = join("report", report.id, report.date) + ".csv";'],
          ["-", "  if (report.rows.length === 0) return null;"],
          ["+", "  if (report.rows.length === 0 || report.locked) return null;"],
          ["+", '  const label = "Export \u202Egnp.vsc\u202C";'],
          ["+", '  if (report.owner === "demo-admin\u200B") {'],
          ["+", "    audit.note(name);"],
          ["+", "  }"],
          [" ", "  const body = toCsv(report.rows);"],
          ["-", "  return save(name, body);"],
          ["+", "  return save(name, body, { label });"],
          [" ", "}"],
        ]),
      },
    ],
  },
  "src/export.test.ts": {
    path: "src/export.test.ts",
    status: "added",
    binary: false,
    tooLarge: false,
    hunks: [
      {
        id: "0000000000000002",
        oldStart: 0,
        oldLines: 0,
        newStart: 1,
        newLines: 4,
        header: "@@ -0,0 +1,4 @@",
        lines: lines(1, [
          ["+", 'test("the export name carries the date", () => {'],
          ["+", '  const report = { id: "demo-1", date: "2026-12-24", rows: [[1]] };'],
          ["+", '  expect(exportReport(report)).toContain("demo-1-2026-12-24");'],
          ["+", "});"],
        ]).map((l) => ({ ...l, oldNo: null })),
      },
    ],
  },
  "assets/export-icon.png": {
    path: "assets/export-icon.png",
    status: "untracked",
    binary: true,
    tooLarge: false,
    hunks: [],
  },
};

const one = (name: string) => ({
  panes: [{ tabs: [chatTab(name)], active: chatTab(name) }],
  focus: 0,
});

const MARKS = {
  version: 1,
  sessions: {
    h1: { at: 3, pinned: true, name: "Sync job: retry with backoff" },
    h4: { at: 2, pinned: true },
    h3: { at: 1, unread: true },
    h5: { at: 1, unread: true },
    h6: { at: 1, archived: true },
    h7: { at: 1, archived: true, unread: true },
  },
};

const brief = (name: string, running: boolean) =>
  history(
    ready(name),
    sent(1, "Look at the failing nightly build."),
    reply(`${name}-a1`, "Reading the build log now."),
    ...(running ? [] : [turnEnd]),
  );

const rewound: RewindAnswer = {
  outcome: "rewound",
  filesChanged: ["src/export.ts", "src/export.test.ts", "docs/guide.md", "assets/export-icon.png"],
  insertions: 12,
  deletions: 40,
  skipped: 1,
};

const forked = (name: string): ComposerFake["fork"] => ({
  session: {
    ...live(name, "ready"),
    key: `demo-${name}-fork`,
    agentSessionId: `demo-session-${name}-fork`,
  },
  events: [
    {
      kind: "ready",
      agentSessionId: `demo-${name}-fork`,
      model: "demo-medium",
      permissionMode: "auto",
      cwd: dir(name),
      mcpServers: [],
      slashCommands: [],
    },
    { kind: "userMessage", text: "Add an export button to the report page, with a test." },
    reply(`${name}-f1`, "The button is in place and the new test passes."),
  ],
});

type Base = Omit<DemoScene, "live" | "history" | "layout">;

export function composerScene(state: ComposerState, base: Base, chat: DemoScene): DemoScene {
  const solo = (name: string, s: LiveSession["state"], h: AgentHistoryEntry[], c = {}) => ({
    ...base,
    live: [live(name, s)],
    history: { [`demo-${name}`]: h },
    layout: one(name),
    composer: c,
  });
  switch (state) {
    case "attachments":
    case "image-preview":
    case "mention-picker":
    case "mode-cycle":
      return solo("atlas", "ready", brief("atlas", false), attachScene("atlas"));
    case "queue":
      return {
        ...base,
        live: [live("quarry", "running"), live("relay", "running")],
        history: { "demo-quarry": brief("quarry", true), "demo-relay": brief("relay", true) },
        layout: {
          panes: [
            { tabs: [chatTab("quarry")], active: chatTab("quarry") },
            { tabs: [chatTab("relay")], active: chatTab("relay") },
          ],
          focus: 0,
        },
      };
    case "message-actions":
      return solo("mosaic", "ready", editedHistory("mosaic"), {
        picks: [ATTACHED(dir("mosaic"))],
        reply: "Both screenshots show the old button; I'll match the new one to them.",
      });
    case "message-actions-running":
      return solo("nimbus", "running", brief("nimbus", true));
    case "rewind":
      return solo("ember", "ready", editedHistory("ember"), {
        rewinds: { [ids(2)]: rewound },
      });
    case "tasks":
      return solo("tidal", "running", tasksHistory("tidal"));
    case "changes":
      return solo("cobalt", "ready", editedHistory("cobalt"), { changes: CHANGES, diffs: DIFFS });
    case "session-marks":
    case "rename-dialog":
      return { ...chat, storage: { [META_KEY]: JSON.stringify(MARKS) } };
    case "session-filter":
      return {
        ...chat,
        storage: { [META_KEY]: JSON.stringify(MARKS), [FILTER_KEY]: "archived" },
      };
    case "terminal-tab":
      return solo("granite", "ready", brief("granite", false));
    case "fork-tab":
      return solo("prism", "ready", editedHistory("prism"), { fork: forked("prism") });
  }
}
