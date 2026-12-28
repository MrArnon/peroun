import type { HookRun, SessionSample } from "../config/types";
import {
  ALPHA,
  BETA_PROJECT,
  demoItems,
  demoOff,
  INSTRUCTIONS_PATH,
  INSTRUCTIONS_TEXT,
} from "./configData";
import { demoDeleted, demoOthers, demoPlugins, OTHER_TEXTS } from "./configExtras";
import type { ConfigFake } from "./fakeConfig";
import type { EditorFake } from "./fakeEditor";
import { chatTab, history, live, ready } from "./parts";
import type { DemoScene } from "./scenes";

/** Scenes of the agent configuration view, its forms, hooks, reviews and notices. */
export const CONFIG_STATES = [
  "config-settings",
  "config-hooks",
  "config-files",
  "config-form",
  "config-review",
  "config-run",
  "config-editor",
  "config-notice",
  "config-plugin-items",
  "config-imports",
  "config-other-agents",
  "config-run-session",
  "config-move-key",
  "config-deleted",
] as const;
export type ConfigState = (typeof CONFIG_STATES)[number];

export const CONFIG_TITLES: Record<ConfigState, string> = {
  "config-settings": "Agent configuration: five levels, an overridden model and a hidden value",
  "config-hooks": "Hooks at two levels, one off, a managed hook and the all-hooks line",
  "config-files": "Files of every kind, an overridden agent and a front matter problem",
  "config-form": "The permissions form open on the project level",
  "config-review": "The review dialog with a diff, a command to confirm and its reach",
  "config-run": "A hook's test-run that blocks, with both outputs and a cut line",
  "config-editor": "An instructions file in the editor with the review open before a save",
  "config-notice": "A restart notice in a chat and the session menu's Restart session",
  "config-plugin-items": "A plugin's agent, command and hook beside the levels' own, read-only",
  "config-imports":
    "An instructions file's imports, one missing and one outside, and a skill's files",
  "config-other-agents": "Other agents' files, read-only, with one file's masked text open",
  "config-run-session": "A test-run with an open session as its sample, run through bash.exe",
  "config-move-key": "A key moved from the settings to a connection profile, with its review",
  "config-deleted": "Deleted files with their backups, ready to restore",
};

const TAB: Record<ConfigState, string> = {
  "config-settings": "settings",
  "config-hooks": "hooks",
  "config-files": "files",
  "config-form": "settings",
  "config-review": "hooks",
  "config-run": "hooks",
  "config-editor": "files",
  "config-notice": "settings",
  "config-plugin-items": "files",
  "config-imports": "files",
  "config-other-agents": "other",
  "config-run-session": "hooks",
  "config-move-key": "settings",
  "config-deleted": "files",
};

export const RESTART_NOTICE =
  "Agent configuration changed (hooks). Restart the session to use it: Session menu, Restart session.";

const RUN: HookRun = {
  code: 2,
  timedOut: false,
  ms: 412,
  stdout:
    "checking: rm -rf ../shared/build\nresolved: /work/demo/shared/build\n" +
    "the path is outside the project folder\n",
  stderr: "Blocked: rm -rf reaches outside alpha/; run it from the shared folder instead\n",
  stdoutCut: 1536,
  stderrCut: 0,
  outcome: "blocks",
  decision: null,
  stillOpen: false,
};

const SESSION_SAMPLE: SessionSample = {
  sample: `${JSON.stringify(
    {
      session_id: "demo-session-alpha",
      cwd: "/work/demo/alpha",
      hook_event_name: "PreToolUse",
      permission_mode: "auto",
      tool_name: "Bash",
      tool_input: { command: "npm run lint -- --fix", description: "Fix the lint warnings" },
    },
    null,
    2,
  )}\n`,
  note: null,
};

const SESSION_RUN: HookRun = {
  code: 0,
  timedOut: false,
  ms: 238,
  stdout: "checking: npm run lint -- --fix\nthe command stays inside the project folder\n",
  stderr: "",
  stdoutCut: 0,
  stderrCut: 0,
  outcome: "continues",
  decision: null,
  stillOpen: false,
  shell: "bash.exe",
};

const EDITOR: EditorFake = {
  viewer: {
    root: ALPHA,
    files: [{ path: INSTRUCTIONS_PATH, kind: "markdown", source: { text: INSTRUCTIONS_TEXT } }],
    picks: [],
  },
  tree: ["INSTRUCTIONS.md"],
  status: { repo: false, branch: null, entries: [], truncated: false },
  staged: {},
  search: { files: [], matches: 0, capped: false, timedOut: false, error: null },
  languages: [],
  folders: [],
};

const chat = (name: string, prompt: string, reply: string, ...more: Parameters<typeof history>) =>
  history(
    ready(name),
    { kind: "userPrompt", text: prompt },
    {
      kind: "assistantMessage",
      messageId: `${name}-1`,
      blocks: [{ type: "text", text: reply }],
    },
    { kind: "turnEnd", isError: false, durationMs: 2100 },
    ...more,
  );

const ALPHA_CHAT = (state: ConfigState) =>
  chat(
    "alpha",
    "Add a check that stops commands reaching outside the project.",
    "The check script is in place; turn its hook on in the project settings to use it.",
    ...(state === "config-notice" ? [{ kind: "notice" as const, text: RESTART_NOTICE }] : []),
  );

const BETA_CHAT = chat(
  "beta-project",
  "List the make targets.",
  "There are four: build, test, lint and clean.",
);

export function configScene(
  state: ConfigState,
  base: Omit<DemoScene, "live" | "history" | "layout">,
): DemoScene {
  const config: ConfigFake = {
    items: demoItems({ key: state === "config-move-key" }),
    off: demoOff(),
    run: state === "config-run-session" ? SESSION_RUN : RUN,
    check: "demo-cfg-12",
    plugins: demoPlugins(),
    others: demoOthers(),
    otherTexts: OTHER_TEXTS,
    deleted: demoDeleted(),
    sessionSamples: { "demo-alpha": SESSION_SAMPLE },
    ...(state === "config-review"
      ? { reach: { sessions: 2, restart: 1, categories: ["hooks"] } }
      : {}),
  };
  const second = {
    ...live("alpha", "ready"),
    key: "demo-alpha-docs",
    agentSessionId: "demo-session-alpha-docs",
  };
  return {
    ...base,
    repos: [ALPHA, BETA_PROJECT],
    live: [
      live("alpha", "ready"),
      live("beta-project", "ready"),
      ...(state === "config-review" ? [second] : []),
    ],
    history: {
      "demo-alpha": ALPHA_CHAT(state),
      "demo-beta-project": BETA_CHAT,
      "demo-alpha-docs": chat("alpha", "Proofread the guide.", "Two typos fixed."),
    },
    layout: { panes: [{ tabs: [chatTab("alpha")], active: chatTab("alpha") }], focus: 0 },
    storage: {
      "peroun.config.folder": ALPHA,
      "peroun.config.tab": TAB[state],
    },
    config,
    ...(state === "config-editor"
      ? { editor: EDITOR, files: [...base.files, INSTRUCTIONS_PATH] }
      : {}),
  };
}
