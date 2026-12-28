import type { QueryTool } from "../api";
import type { DemoFile, ViewerFake } from "./fakeViewer";
import { QUARTER_LAYOUT, QUARTER_OUTLINE, READINGS, SHIPMENTS, TUNING } from "./followUpData";
import { LIMITS, SITE_CSS, SITE_PAGE } from "./followUpTexts";
import { chatTab, dir, history, live, ready } from "./parts";
import type { DemoScene } from "./scenes";

/** Scenes of the viewers' follow-up: review, tables, documents, the system preview and drops. */
export const FOLLOW_UP_STATES = [
  "review-comments",
  "review-diff",
  "table-filters",
  "table-sql",
  "table-isolated",
  "html-files",
  "slides-layout",
  "notebook-widgets",
  "pdf-outline",
  "system-preview",
  "pane-drop",
] as const;
export type FollowUpState = (typeof FOLLOW_UP_STATES)[number];

export const FOLLOW_UP_TITLES: Record<FollowUpState, string> = {
  "review-comments": "Two changes, one accepted, two comments and the session menu",
  "review-diff": "Side-by-side diff: a comment on removed lines and a rejected change",
  "table-filters": "A CSV with the filter row and two conditions",
  "table-sql": "The SQL bar with a cut result",
  "table-isolated": "A Parquet table read in a separate process",
  "html-files": "An HTML page with its stylesheet, picture and font, and files not found",
  "slides-layout": "A deck drawn as slides: title, bullets, picture, table and chart box",
  "notebook-widgets": "Still widgets in a box and a coloured traceback",
  "pdf-outline": "A PDF with its outline open",
  "system-preview": "A file with no viewer and the system's still preview",
  "pane-drop": "A file dragged over a pane",
};

const ROOT = dir("beta");
const at = (rel: string) => `${ROOT}/${rel}`;

const TOOL: QueryTool = {
  found: true,
  path: "/opt/demo/bin/duckdb",
  version: "1.4.2",
  usable: true,
  line: null,
  chosen: false,
  spreadsheet: false,
};

const FILES: DemoFile[] = [
  {
    path: at("src/limits.ts"),
    kind: "code",
    language: "ts",
    source: { text: LIMITS.now },
    head: LIMITS.head,
  },
  {
    path: at("data/shipments.csv"),
    kind: "table",
    source: { text: "" },
    bytes: 612_480,
    table: SHIPMENTS,
  },
  {
    path: at("data/readings.parquet"),
    kind: "table",
    source: { text: "" },
    bytes: 1_843_200,
    table: READINGS,
  },
  { path: at("site/index.html"), kind: "html", language: "html", source: { text: SITE_PAGE } },
  { path: at("site/css/site.css"), kind: "code", language: "css", source: { text: SITE_CSS } },
  {
    path: at("site/img/badge.png"),
    kind: "image",
    mediaType: "image/png",
    source: { drawn: [480, 160], label: "DEMO CLUB" },
  },
  {
    path: at("site/fonts/demo-marks.ttf"),
    kind: "other",
    mediaType: "font/ttf",
    source: { asset: "demo-marks.ttf" },
  },
  {
    path: at("slides/quarter.pptx"),
    kind: "pptx",
    source: { text: "" },
    bytes: 48_210,
    deck: {
      outline: QUARTER_OUTLINE,
      layout: QUARTER_LAYOUT,
      media: { "ppt/media/image1.png": { drawn: [960, 540], label: "Loading bay, fake photo" } },
    },
  },
  {
    path: at("notebooks/tuning.ipynb"),
    kind: "notebook",
    source: { text: "{}" },
    bytes: 9_120,
    notebook: TUNING,
  },
  {
    path: at("docs/handbook.pdf"),
    kind: "pdf",
    mediaType: "application/pdf",
    source: { fixture: "pdf/pi-outline.pdf" },
  },
  {
    path: at("media/demo-clip.mkv"),
    kind: "other",
    source: { text: "" },
    bytes: 31_457_280,
    preview: { drawn: [640, 360], label: "Frame at 00:00:12" },
  },
  {
    path: at("notes/plan.md"),
    kind: "markdown",
    language: "md",
    source: { text: "# Plan\n\nA fake note dropped on a pane.\n" },
  },
];

const PICKS: Record<FollowUpState, string[]> = {
  "review-comments": ["src/limits.ts"],
  "review-diff": ["src/limits.ts"],
  "table-filters": ["data/shipments.csv"],
  "table-sql": ["data/shipments.csv"],
  "table-isolated": ["data/readings.parquet"],
  "html-files": ["site/index.html"],
  "slides-layout": ["slides/quarter.pptx"],
  "notebook-widgets": ["notebooks/tuning.ipynb"],
  "pdf-outline": ["docs/handbook.pdf"],
  "system-preview": [],
  "pane-drop": [],
};

const BETA_CHAT = history(
  ready("beta"),
  { kind: "userPrompt", text: "Hold each job's limits to sane bounds." },
  {
    kind: "assistantMessage",
    messageId: "beta-1",
    blocks: [
      {
        type: "text",
        text: "The defaults are higher now and limitsFor clamps what a job asks for; see src/limits.ts:20.",
      },
    ],
  },
  { kind: "turnEnd", isError: false, durationMs: 2100 },
);

// Tables keep their filter and sort in the fake core, so each scene starts from a fresh copy.
const fresh = (f: DemoFile): DemoFile =>
  f.table ? { ...f, table: { ...f.table, info: { ...f.table.info } } } : f;

export function followUpScene(
  state: FollowUpState,
  base: Omit<DemoScene, "live" | "history" | "layout">,
): DemoScene {
  const panes = state === "pane-drop" ? ["beta", "gamma"] : ["beta"];
  const viewer: ViewerFake = {
    root: ROOT,
    files: FILES.map(fresh),
    picks: PICKS[state].map(at),
    queryTool: TOOL,
  };
  return {
    ...base,
    files: [...base.files, at("src/limits.ts")],
    live: panes.map((name) => live(name, "ready")),
    history: Object.fromEntries(
      panes.map((name) => [`demo-${name}`, name === "beta" ? BETA_CHAT : history(ready(name))]),
    ),
    layout: {
      panes: panes.map((name) => ({ tabs: [chatTab(name)], active: chatTab(name) })),
      focus: 0,
    },
    viewer,
    platform: state === "system-preview" ? "Win32" : undefined,
  };
}
