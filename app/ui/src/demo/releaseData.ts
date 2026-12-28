import type { AgentEvent, ModelOption, SlashCommand, TaskInfo } from "../agent-types";
import type { StatusEntry, StatusList, TranscriptItem } from "../api";

const EFFORTS = ["low", "medium", "high", "max"];

export const MODELS: ModelOption[] = [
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
  },
  {
    value: "demo-large",
    displayName: "Large model with a long demo name",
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

export const COMMANDS: SlashCommand[] = [
  { name: "clear", description: "Start a fresh conversation", argumentHint: "" },
  { name: "compact", description: "Summarise the conversation so far", argumentHint: "[focus]" },
  { name: "context", description: "Show how much of the context is in use", argumentHint: "" },
  { name: "hydrate-cache", description: "Fill the demo cache before a run", argumentHint: "" },
  {
    name: "demo-tools:draft-notes",
    description: "Draft release notes from the merged changes",
    argumentHint: "[since]",
  },
  { name: "demo-tools:tidy", description: "Tidy the imports of changed files", argumentHint: "" },
  { name: "review", description: "Review the changes on this branch", argumentHint: "[branch]" },
];

export const models = (current: string | null, effort: string | null): AgentEvent => ({
  kind: "models",
  models: MODELS,
  current,
  effort,
});

const lines = (n: number, word: string) =>
  Array.from({ length: n }, (_, i) => `${word} ${i + 1}`).join("\n");

export const FOLDED: AgentEvent = {
  kind: "assistantMessage",
  messageId: "forge-1",
  blocks: [
    { type: "text", text: "I'll widen the timeout, add the fixture and run the suite." },
    {
      type: "toolUse",
      id: "forge-t1",
      name: "Edit",
      input: {
        file_path: "/work/demo/forge/src/timeouts.ts",
        old_string: lines(3, "const fakeOld ="),
        new_string: lines(12, "const fakeNew ="),
      },
    },
    {
      type: "toolUse",
      id: "forge-t2",
      name: "Write",
      input: {
        file_path: "/work/demo/forge/tests/fixtures/slow-reply.json",
        content: lines(40, '"fake row":'),
      },
    },
    {
      type: "toolUse",
      id: "forge-t3",
      name: "Bash",
      input: { command: "npm test -- --run timeouts", description: "Run the timeout tests" },
    },
  ],
};

export const FOLDED_RESULTS: AgentEvent[] = [
  { kind: "toolResult", toolUseId: "forge-t1", text: "Updated 1 file", isError: false },
  { kind: "toolResult", toolUseId: "forge-t2", text: "Wrote 40 lines", isError: false },
  {
    kind: "toolResult",
    toolUseId: "forge-t3",
    text: "Test files 1 passed (1)\nTests 9 passed (9)",
    isError: false,
  },
];

export const task = (
  t: Partial<TaskInfo> & Pick<TaskInfo, "taskId" | "status" | "description">,
): AgentEvent => ({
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
});

export const TASKS: AgentEvent[] = [
  task({
    taskId: "demo-run-1",
    status: "running",
    description: "Write the upgrade guide",
    kind: "subagent",
    subagentType: "doc-writer",
    tokens: 9_200,
    toolUses: 7,
  }),
  task({ taskId: "demo-run-2", status: "running", description: "npm run test:watch" }),
  task({
    taskId: "demo-run-3",
    status: "running",
    description: "Sweep the fixtures",
    kind: "workflow",
    workflowName: "fixture-sweep",
  }),
  task({
    taskId: "demo-run-4",
    status: "completed",
    description: "Build the docs site",
    durationMs: 38_000,
    summary: "Built 24 fake pages with no warnings.",
  }),
  task({
    taskId: "demo-run-5",
    status: "completed",
    description: "Check the links",
    kind: "subagent",
    subagentType: "link-checker",
    durationMs: 51_000,
    summary: "All 112 fake links answer.",
  }),
];

/** Two background tasks for the chat scene's first session. */
export const CHAT_TASKS: AgentEvent[] = [
  task({
    taskId: "demo-chat-1",
    status: "running",
    description: "Check the other loaders",
    kind: "subagent",
    subagentType: "code-reader",
    tokens: 4_100,
    toolUses: 3,
  }),
  task({
    taskId: "demo-chat-2",
    status: "completed",
    description: "npm run lint",
    durationMs: 12_000,
    summary: "No problems in 18 fake files.",
  }),
];

export const TRANSCRIPT: TranscriptItem[] = [
  { kind: "user", text: "Why does the cache drop the newest entry first?", ts: null },
  {
    kind: "assistant",
    text: "It does not: the eviction walks from the oldest entry. The test named it backwards.",
    ts: null,
  },
  { kind: "toolCall", name: "Read", summary: "src/cache.ts", ts: null },
  { kind: "toolResult", text: "export function evict(...)", isError: false },
  { kind: "assistant", text: "Renamed the test to match what the code does.", ts: null },
];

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

const status = (branch: string, entries: StatusEntry[]): StatusList => ({
  repo: true,
  branch,
  truncated: false,
  entries,
});

export const LIBS = Array.from({ length: 14 }, (_, i) => `lib-${String(i + 1).padStart(2, "0")}`);

export const ALPHA_TREE = [
  "docs/",
  "docs/loader.md",
  "scripts/",
  "scripts/release.sh",
  "src/",
  "src/config.test.ts",
  "src/config.ts",
  "README.md",
  "package.json",
];

export const ALPHA_STATUS = status("demo/blank-lines", [
  entry("src/config.ts", { unstaged: "modified" }),
  entry("src/config.test.ts", { untracked: true }),
]);

export const HARBOR_TREE = [
  "apps/",
  "apps/web/",
  "apps/web/index.ts",
  "packages/",
  ...LIBS.flatMap((l) => [`packages/${l}/`, `packages/${l}/README.md`]),
  "report-engine/",
  "report-engine/src/",
  "report-engine/src/render.ts",
  "report-engine/README.md",
  "ui-kit/",
  "ui-kit/src/",
  "ui-kit/src/Badge.tsx",
  "ui-kit/src/Button.tsx",
  "ui-kit/package.json",
  "vendor-sdk/",
  "vendor-sdk/client.ts",
  "README.md",
  "package.json",
];

export const HARBOR_STATUS = status("demo/nested", [
  entry("README.md", { unstaged: "modified" }),
  entry("apps/web/index.ts", { unstaged: "modified" }),
]);

export const NESTED_STATUS: Record<string, StatusList> = {
  "ui-kit": status("main", [
    entry("src/Button.tsx", { unstaged: "modified" }),
    entry("src/Badge.tsx", { untracked: true }),
  ]),
  "report-engine": status("main", [entry("src/render.ts", { staged: "added" })]),
  "vendor-sdk": status("main", [entry("client.ts", { unstaged: "modified" })]),
  ...Object.fromEntries(LIBS.map((l) => [`packages/${l}`, status("main", [])])),
};

export const BADGE = `import type { ReactNode } from "react";

/** A small fake label beside a heading. */
export function Badge({ children }: { children: ReactNode }) {
  return <span className="demo-badge">{children}</span>;
}
`;

export const HTML_STYLES = `<!doctype html>
<html lang="en">
<head>
<meta charset="utf-8">
<title>Fake opening hours</title>
<style>
  body { margin: 24px; font-family: Georgia, serif; background: #fdf6e3; color: #2b2b2b; }
  .note { border-left: 6px solid #2f6f80; padding: 8px 12px; background: #e3eef1; }
</style>
<link rel="stylesheet" href="https://styles.example.invalid/theme.css">
<script>document.documentElement.dataset.ran = "head";</script>
</head>
<body>
<h1 style="color: #8a3b12; letter-spacing: 0.04em">Fake opening hours</h1>
<p class="note">These inline styles apply: the page is cream, this box is blue-grey.</p>
<p id="ran">The page's script did not run.</p>
<script>document.getElementById("ran").textContent = "The page's script ran.";</script>
</body>
</html>
`;
