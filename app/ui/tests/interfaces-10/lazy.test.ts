import { expect, test } from "vitest";
import { read, staticGraph } from "./source";

// Modules the initial code never imports statically (spec, Budgets; Amendments from P10-S1, P1).
const LAZY = [
  "changes/scm/SourceControl.tsx",
  "explorer/actions/FileActions.tsx",
  "workspace/mcpRecheck.ts",
  "workspace/terminalNotify.ts",
  "workspace/TerminalNotifySettings.tsx",
  "profiles/AccountSignIn.tsx",
  "profiles/accountApi.ts",
  "changes/scmApi.ts",
];

const BUDGETS: Record<string, number> = {
  SourceControl: 8,
  FileActions: 4,
  mcpRecheck: 2,
  ExplorerPanel: 8,
  AgentSettings: 6,
  SignInCard: 3,
  terminalAttach: 3,
  terminalNotify: 2,
  AccountSignIn: 4,
  ProfileForm: 4,
  ContextMenu: 2,
  agentsApi: 1,
  markdownGfm: 8,
  targetLink: 3,
  turnFold: 2,
  otherFolders: 3,
  dirty: 2,
  ChangesView: 16,
  EditorView: 16,
  treeDrag: 3,
  TasksPanel: 6,
  PlanCard: 2,
  SettingsView: 5,
  ExtensionsView: 30,
};

test("new_slots_are_lazy", () => {
  const initial = staticGraph("main.tsx");
  expect(initial.has("App.tsx"), "the walk reaches the app").toBe(true);
  expect(initial.has("workspace/Workspace.tsx")).toBe(true);
  for (const rel of LAZY) expect(initial.has(rel), `${rel} is not in the initial code`).toBe(false);
  const gfm = [...initial].filter((rel) => /markdownGfm/.test(rel));
  expect(gfm, "the Markdown syntax loads after the first paint").toEqual([]);
});

test("new_slots_have_their_budgets", () => {
  for (const [name, kb] of Object.entries(BUDGETS)) {
    const text = read(`app/ui/lazy-chunks.d/${name}.json`);
    expect(JSON.parse(text), name).toEqual({ kb });
  }
});
