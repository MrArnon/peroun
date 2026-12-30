import type { AgentEvent } from "../agent-types";
import type { AgentHistoryEntry, HostEntry, LiveSession } from "../api";
import type { Layout } from "../workspace/store";
import { DEMO_ACCOUNT } from "./fakeAgents";
import type { Release11Fake } from "./fakeRelease11";
import { managerScene } from "./manager";
import { chatTab, dir, history, live, ready } from "./parts";
import {
  BRANCHES,
  FILES_TREE,
  fourPanes,
  HOOK_FAILED,
  LINK_FILES,
  LINK_REPLY,
  LINK_VIEWER,
  OTHER_STATES,
  otherSessions,
  PLAN,
  PLUGIN_SERVER,
  QUARRY_CHANGES,
  quarryEditor,
  reply,
  repoState,
  SHELL_TEXT,
  SIGN_IN_AGENTS,
  SIGN_IN_METHODS,
  signInStates,
  WIDE_CHANGES,
  WIDE_DIFFS,
  WIDE_PATH,
} from "./release11Data";
import { EXTRA_STATES, EXTRA_TITLES, extraScene } from "./release11Extra";
import { FOLDED, FOLDED_RESULTS, models } from "./releaseData";
import type { DemoScene } from "./scenes";

/** Scenes of the 1.1 release: source control, file actions, terminals, sign-in and more. */
export const RELEASE11_STATES = [
  "p10-plan-card",
  "p10-plugins-marker",
  "p10-terminal-moved",
  "p10-diff-wide",
  "p10-stage",
  "p10-commit",
  "p10-terminal-drop",
  "p10-file-actions",
  "p10-sign-in",
  "p10-tools-unfolded",
  "p10-four-panes",
  "p10-links",
  "p10-other-folders",
  ...EXTRA_STATES,
] as const;
export type Release11State = (typeof RELEASE11_STATES)[number];

export const RELEASE11_TITLES: Record<Release11State, string> = {
  "p10-plan-card": "A plan card with typed feedback and Send and keep planning",
  "p10-plugins-marker": "The marker naming a plugin's server, and the MCP tab's problem rows",
  "p10-terminal-moved": "A terminal tab just moved to the second pane, its prompt and colours",
  "p10-diff-wide": "Changes with an untracked file whose longest line is wider than the pane",
  "p10-stage": "Changes: Not staged, row and hunk actions, a running step's Stop",
  "p10-commit": "The commit box, the branch menu open, ↑2 ↓1 and a hook failure's output",
  "p10-terminal-drop": "A terminal after a drop of two quoted paths",
  "p10-file-actions": "The tree's menu with its new items, a name field with its error line",
  "p10-sign-in": "Settings → Agents with each sign-in state, and a start card's terminal sign-in",
  "p10-tools-unfolded": "A turn with Fold all tool details and its rows open",
  "p10-four-panes": "Four panes, each message box's row in one line",
  "p10-links": "A reply with a labelled link, a bare file URL and a name with two dots",
  "p10-other-folders": "The session list with known folders and a collapsed Other folders",
  ...EXTRA_TITLES,
};

type Base = Omit<DemoScene, "live" | "history" | "layout">;

const one = (name: string): Layout => ({
  panes: [{ tabs: [chatTab(name)], active: chatTab(name) }],
  focus: 0,
});

const panes = (names: string[]): Layout => ({
  panes: names.map((n) => ({ tabs: [chatTab(n)], active: chatTab(n) })),
  focus: 0,
});

const turnEnd: AgentEvent = { kind: "turnEnd", isError: false, durationMs: 1800 };

const chatOf = (name: string, prompt: string, answer: string, ...more: AgentEvent[]) =>
  history(
    ready(name),
    models("demo-medium", "high"),
    { kind: "userPrompt", text: prompt },
    reply(`${name}-1`, answer),
    ...more,
    turnEnd,
  );

const scene = (
  base: Base,
  sessions: [string, LiveSession["state"], AgentHistoryEntry[]][],
  layout: Layout,
  extra: Partial<DemoScene> = {},
): DemoScene => ({
  ...base,
  live: sessions.map(([n, s]) => live(n, s)),
  history: Object.fromEntries(sessions.map(([n, , h]) => [`demo-${n}`, h])),
  layout,
  ...extra,
});

const write = (name: string, id: string, rel: string): AgentEvent[] => [
  {
    kind: "assistantMessage",
    messageId: `${name}-w`,
    blocks: [
      {
        type: "toolUse",
        id,
        name: "Write",
        input: { file_path: `${dir(name)}/${rel}`, content: "-- fake" },
      },
    ],
  },
  { kind: "toolResult", toolUseId: id, text: "Wrote 1 file", isError: false },
];

const edited = (name: string, prompt: string, rels: string[], answer: string) =>
  history(
    ready(name),
    models("demo-medium", "high"),
    { kind: "userPrompt", text: prompt } satisfies HostEntry,
    ...rels.flatMap((rel, n) => write(name, `${name}-t${n}`, rel)),
    reply(`${name}-2`, answer),
    turnEnd,
  );

const shell = (echo: boolean): Release11Fake["shell"] => ({
  id: `demo-shell-${echo ? "drop" : "moved"}`,
  text: SHELL_TEXT,
  echo,
});

export function release11Scene(state: Release11State, base: Base, now: number): DemoScene {
  switch (state) {
    case "p10-plan-card":
      return scene(
        base,
        [
          [
            "orbit",
            "waiting",
            history(
              ready("orbit", "plan"),
              models("demo-medium", "high"),
              { kind: "userPrompt", text: "Plan how to move the export job to the worker." },
              reply("orbit-1", "Here is the plan; tell me what to change before I start."),
              { kind: "planRequest", requestId: "demo-plan-1", plan: PLAN },
            ),
          ],
        ],
        one("orbit"),
      );
    case "p10-plugins-marker": {
      const ext = managerScene(now);
      const failed = [
        {
          name: PLUGIN_SERVER,
          status: "failed" as const,
          source: "plugin",
          scope: null,
          error: "Connection closed",
          toolCount: 0,
          serverVersion: null,
        },
      ];
      ext.live = { "demo-kestrel": failed, "demo-lumen": failed };
      return scene(
        base,
        [
          ["kestrel", "ready", chatOf("kestrel", "Search the notes.", "The search tool failed.")],
          ["lumen", "ready", chatOf("lumen", "List the notes.", "I could not reach the notes.")],
        ],
        panes(["kestrel", "lumen"]),
        { ext },
      );
    }
    case "p10-terminal-moved":
      return scene(
        base,
        [
          ["granite", "ready", chatOf("granite", "Build the site.", "The build passed.")],
          ["relay", "ready", chatOf("relay", "Check the logs.", "The logs are clean.")],
        ],
        panes(["granite", "relay"]),
        { release11: { shell: shell(false) } },
      );
    case "p10-terminal-drop":
      return scene(
        base,
        [["granite", "ready", chatOf("granite", "Build the site.", "The build passed.")]],
        one("granite"),
        { release11: { shell: shell(true) } },
      );
    case "p10-diff-wide":
      return scene(
        base,
        [
          [
            "ledger",
            "ready",
            edited(
              "ledger",
              "Seed the rates table with fake rows.",
              [WIDE_PATH],
              "Added the seed.",
            ),
          ],
        ],
        one("ledger"),
        { composer: { changes: WIDE_CHANGES, diffs: WIDE_DIFFS } },
      );
    case "p10-stage":
    case "p10-commit": {
      const commit = state === "p10-commit";
      return scene(
        base,
        [
          [
            "quarry",
            "ready",
            edited(
              "quarry",
              "Read rows split by semicolons, and tidy the formats.",
              ["src/parse.ts", "src/format.ts", "notes/todo.md"],
              "Both files are changed; the note lists what is left.",
            ),
          ],
        ],
        one("quarry"),
        {
          composer: { changes: QUARRY_CHANGES },
          editor: quarryEditor(),
          release11: {
            repo: repoState(commit ? { ahead: 2, behind: 1 } : {}),
            branches: BRANCHES,
            commit: commit ? HOOK_FAILED : undefined,
            slowSync: !commit,
          },
        },
      );
    }
    case "p10-file-actions":
      return scene(
        base,
        [["harbor", "ready", chatOf("harbor", "Add a report test.", "Added src/report.test.ts.")]],
        one("harbor"),
        {
          editor: {
            ...quarryEditor(),
            viewer: { root: dir("harbor"), files: [], picks: [] },
            tree: [...FILES_TREE],
            status: { repo: true, branch: "main", truncated: false, entries: [] },
            staged: {},
          },
          storage: { "peroun.treeDragHintSeen": "1" },
          release11: {},
        },
      );
    case "p10-sign-in":
      return {
        ...scene(base, [], one("vega")),
        live: [{ ...live("vega", "waiting", null, null), agentId: "beta-agent" }],
        history: {
          "demo-vega": history({ kind: "authRequired", methods: SIGN_IN_METHODS }),
        },
        agents: {
          list: SIGN_IN_AGENTS.map((a) => ({ ...a })),
          methods: SIGN_IN_METHODS,
          status: signInStates(DEMO_ACCOUNT),
        },
      };
    case "p10-tools-unfolded":
      return scene(
        base,
        [
          [
            "forge",
            "ready",
            history(
              ready("forge"),
              models("demo-medium", "high"),
              { kind: "userPrompt", text: "Give the slow replies more time and test it." },
              FOLDED,
              ...FOLDED_RESULTS,
              reply("forge-2", "The timeout is 12 s now and the nine tests pass."),
              turnEnd,
            ),
          ],
        ],
        one("forge"),
      );
    case "p10-four-panes":
      return scene(
        base,
        fourPanes.map((n): [string, LiveSession["state"], AgentHistoryEntry[]] => [
          n,
          "ready",
          chatOf(n, "Check the fake build.", "The fake build is green."),
        ]),
        panes(fourPanes),
      );
    case "p10-links":
      return scene(
        base,
        [["atlas", "ready", chatOf("atlas", "Where are the notes and totals?", LINK_REPLY)]],
        one("atlas"),
        {
          files: [...base.files, ...LINK_FILES],
          viewer: { root: dir("atlas"), files: LINK_VIEWER, picks: [] },
        },
      );
    case "p10-other-folders":
      return {
        ...scene(base, [], one("alpha")),
        live: [live("alpha", "ready")],
        history: {
          "demo-alpha": chatOf("alpha", "Add a retry to the sync job.", "Added it, with a test."),
        },
        sessions: otherSessions(now),
        release11: { folders: OTHER_STATES },
      };
    case "p10-plan-limits":
    case "p10-account-sign-in":
    case "p10-terminal-notify":
      return extraScene(state, base, now);
  }
}
