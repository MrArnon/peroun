import type { HookRun } from "../config/types";
import {
  ALPHA,
  BETA_PROJECT,
  demoItems,
  demoOff,
  INSTRUCTIONS_PATH,
  INSTRUCTIONS_TEXT,
} from "./configData";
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
    items: demoItems(),
    off: demoOff(),
    run: RUN,
    check: "demo-cfg-12",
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
