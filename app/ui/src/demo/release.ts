import type { AgentEvent } from "../agent-types";
import type { AgentHistoryEntry, LiveSession } from "../api";
import { COLLAPSE_DEFAULT_KEY } from "../groupPrefs";
import { NOTIFY_IN_FRONT_KEY } from "../workspace/attention";
import type { Layout } from "../workspace/store";
import { editorScene } from "./editors";
import type { EditorFake } from "./fakeEditor";
import type { DemoFile } from "./fakeViewer";
import { chatTab, dir, history, live, ready } from "./parts";
import {
  ALPHA_STATUS,
  ALPHA_TREE,
  BADGE,
  CHAT_TASKS,
  COMMANDS,
  FOLDED,
  FOLDED_RESULTS,
  HARBOR_STATUS,
  HARBOR_TREE,
  HTML_STYLES,
  MODELS,
  models,
  NESTED_STATUS,
  TASKS,
  TRANSCRIPT,
} from "./releaseData";
import type { DemoScene } from "./scenes";

/** Scenes of the 1.0 release: options before the first answer, tasks, panes, the tree and more. */
export const RELEASE_STATES = [
  "p9-new-session",
  "p9-slash",
  "p9-two-widths",
  "p9-context",
  "p9-tools-folded",
  "p9-tasks-bar",
  "p9-find",
  "p9-search",
  "p9-transcript",
  "p9-new-file",
  "p9-panes",
  "p9-tree-drag",
  "p9-nested",
  "p9-link-menu",
  "p9-notify",
  "p9-html-styles",
] as const;
export type ReleaseState = (typeof RELEASE_STATES)[number];

export const RELEASE_TITLES: Record<ReleaseState, string> = {
  "p9-new-session": "A new session before the agent answered: a mode pick waiting",
  "p9-slash": "A plugin's slash command found by part of its name",
  "p9-two-widths": "Two panes of different widths, the model menu open in the narrow one",
  "p9-context": "The context line at 23 % and at 85 %",
  "p9-tools-folded": "An edit, a write and a shell call, folded",
  "p9-tasks-bar": "The tasks bar with three running and two finished, the panel open",
  "p9-find": "The editor's find and replace bar on the second of five matches",
  "p9-search": "The Search panel with an empty include field",
  "p9-transcript": "A past session's transcript with its two buttons",
  "p9-new-file": "A new file in a nested repository, shown as itself",
  "p9-panes": "Three panes with resized widths and a divider focused",
  "p9-tree-drag": "A file dragged from the tree over a message box, Shift held",
  "p9-nested": "Two nested repositories with their own marks, one not checked",
  "p9-link-menu": "A chat link's menu with Open with…",
  "p9-notify": "Notifications: the in-front switch, a test counting down and a notice",
  "p9-html-styles": "An HTML page: inline styles shown, its stylesheet and script blocked",
};

type Base = Omit<DemoScene, "live" | "history" | "layout">;

const HARBOR = dir("harbor");
const inHarbor = (rel: string) => `${HARBOR}/${rel}`;
export const BADGE_PATH = inHarbor("ui-kit/src/Badge.tsx");
const HTML_PATH = dir("mesa/site/hours.html");
const REPORT_PATH = dir("mesa/docs/report.md");

const panes = (names: string[], sizes?: number[], focus = 0): Layout => ({
  panes: names.map((n, i) => ({
    tabs: [chatTab(n)],
    active: chatTab(n),
    ...(sizes ? { size: sizes[i] } : {}),
  })),
  focus,
});

const reply = (id: string, text: string): AgentEvent => ({
  kind: "assistantMessage",
  messageId: id,
  blocks: [{ type: "text", text }],
});

const turnEnd: AgentEvent = { kind: "turnEnd", isError: false, durationMs: 2100 };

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

const HARBOR_FILES: DemoFile[] = [
  {
    path: BADGE_PATH,
    kind: "code",
    language: "tsx",
    source: { text: BADGE },
    head: "",
    repoRoot: inHarbor("ui-kit"),
    untracked: true,
  },
];

const harbor = (picks: string[]): EditorFake => ({
  viewer: { root: HARBOR, files: HARBOR_FILES, picks },
  tree: HARBOR_TREE,
  status: HARBOR_STATUS,
  repos: NESTED_STATUS,
  staged: {},
  search: { files: [], matches: 0, capped: false, timedOut: false, error: null },
  languages: [],
  folders: [],
});

/** The chat scene's first session with its background tasks after its history. */
export const withChatTasks = (h: AgentHistoryEntry[]): AgentHistoryEntry[] => [
  ...h,
  ...CHAT_TASKS.map((event, n) => ({ seq: h.length + n + 1, event })),
];

/** The chat scene's file tree, for the Files panel beside two sessions. */
export const ALPHA_EDITOR: EditorFake = {
  viewer: { root: dir("alpha"), files: [], picks: [] },
  tree: ALPHA_TREE,
  status: ALPHA_STATUS,
  staged: {},
  search: { files: [], matches: 0, capped: false, timedOut: false, error: null },
  languages: [],
  folders: [],
};

const MESA_FILES: DemoFile[] = [
  { path: HTML_PATH, kind: "html", language: "html", source: { text: HTML_STYLES } },
  {
    path: REPORT_PATH,
    kind: "markdown",
    language: "md",
    source: { text: "# Fake report\n\nNumbers made up for the demo.\n" },
  },
];

export function releaseScene(state: ReleaseState, base: Base, chat: DemoScene): DemoScene {
  switch (state) {
    case "p9-new-session":
      return {
        ...scene(base, [], panes(["orbit"]), {
          storage: { "peroun.models.last": JSON.stringify([["default:inherit", MODELS]]) },
          composer: { queued: true },
        }),
        // Before the agent answers, the core knows no mode.
        live: [live("orbit", "starting", null, null)],
        history: { "demo-orbit": [] },
      };
    case "p9-slash":
      return scene(
        base,
        [
          [
            "lumen",
            "ready",
            history(ready("lumen"), models("demo-medium", "high"), {
              kind: "commands",
              commands: COMMANDS,
            }),
          ],
        ],
        panes(["lumen"]),
      );
    case "p9-two-widths":
      return scene(
        base,
        [
          [
            "atlas",
            "ready",
            chatOf("atlas", "Rename the export job.", "Renamed it in four files."),
          ],
          ["relay", "ready", chatOf("relay", "Explain the retry wait.", "It doubles after a try.")],
        ],
        panes(["atlas", "relay"], [1.7, 0.55], 1),
      );
    case "p9-context": {
      const usage = (used: number): AgentEvent => ({
        kind: "contextUsage",
        usedTokens: used,
        windowTokens: 200_000,
      });
      return scene(
        base,
        [
          [
            "kiln",
            "ready",
            chatOf("kiln", "Sum up the open issues.", "Three are open.", usage(46_000)),
          ],
          [
            "quill",
            "ready",
            chatOf("quill", "Read every log of last week.", "Read 212 fake logs.", usage(170_000)),
          ],
        ],
        panes(["kiln", "quill"]),
      );
    }
    case "p9-tools-folded":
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
        panes(["forge"]),
      );
    case "p9-tasks-bar":
      return scene(
        base,
        [
          [
            "tidal",
            "running",
            history(
              ready("tidal"),
              models("demo-medium", "high"),
              {
                kind: "userPrompt",
                text: "Write the guide, keep the tests watching, sweep fixtures.",
              },
              reply("tidal-1", "Started all three in the background."),
              ...TASKS,
            ),
          ],
        ],
        panes(["tidal"]),
      );
    case "p9-find":
      return editorScene("editor", base);
    case "p9-search":
      return editorScene("search", base);
    case "p9-transcript":
      return {
        ...chat,
        transcripts: { h2: TRANSCRIPT },
        storage: { [COLLAPSE_DEFAULT_KEY]: "false" },
      };
    case "p9-new-file":
    case "p9-tree-drag":
    case "p9-nested":
      return scene(
        base,
        [
          [
            "harbor",
            "ready",
            chatOf("harbor", "Add a badge to the kit.", "Added ui-kit/src/Badge.tsx."),
          ],
        ],
        panes(["harbor"]),
        {
          files: [...base.files, BADGE_PATH],
          editor: harbor(state === "p9-new-file" ? [BADGE_PATH] : []),
          storage: state === "p9-tree-drag" ? {} : { "peroun.treeDragHintSeen": "1" },
        },
      );
    case "p9-panes":
      return scene(
        base,
        ["north", "east", "west"].map((n): [string, LiveSession["state"], AgentHistoryEntry[]] => [
          n,
          "ready",
          chatOf(n, "Check the fake build.", "The fake build is green."),
        ]),
        panes(["north", "east", "west"], [1.5, 0.8, 0.7]),
      );
    case "p9-link-menu":
    case "p9-html-styles":
      return scene(
        base,
        [
          [
            "mesa",
            "ready",
            chatOf(
              "mesa",
              "Where did you put the summary?",
              "In docs/report.md, and the page is site/hours.html.",
            ),
          ],
        ],
        panes(["mesa"]),
        {
          files: [...base.files, REPORT_PATH, HTML_PATH],
          viewer: {
            root: dir("mesa"),
            files: MESA_FILES,
            picks: state === "p9-html-styles" ? [HTML_PATH] : [],
          },
          platform: "MacIntel",
        },
      );
    case "p9-notify":
      return { ...chat, storage: { [NOTIFY_IN_FRONT_KEY]: "true" } };
  }
}
