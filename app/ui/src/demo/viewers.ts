import type { DemoFile, ViewerFake } from "./fakeViewer";
import { chatTab, dir, history, live, ready } from "./parts";
import type { DemoScene } from "./scenes";
import { ORDERS, WORKBOOK } from "./viewerTable";
import { BETA, GUIDE, README } from "./viewerTexts";

/** Scenes of the file viewers, each opened the way a user would. */
export const VIEWER_STATES = [
  "viewer-code",
  "viewer-code-changes",
  "viewer-diff-side",
  "viewer-diff-inline",
  "viewer-table",
  "viewer-sheet",
  "viewer-image",
  "viewer-pdf",
  "viewer-markdown",
  "viewer-html",
  "viewer-notebook",
  "viewer-docx",
  "viewer-pptx",
  "viewer-errors",
] as const;
export type ViewerState = (typeof VIEWER_STATES)[number];

export const VIEWER_TITLES: Record<ViewerState, string> = {
  "viewer-code": "Code viewer at a chat link's line, with find",
  "viewer-code-changes": "Changes in place: added, changed and removed lines",
  "viewer-diff-side": "Diff side by side, with fillers",
  "viewer-diff-inline": "Diff inline, three lines of context",
  "viewer-table": "A large CSV while counting, sorted, with the cell bar",
  "viewer-sheet": "A spreadsheet with two sheets, dates and an error cell",
  "viewer-image": "A large picture at Fit, and a transparent one at 100%",
  "viewer-pdf": "A two-page PDF at Fit width with find open",
  "viewer-markdown": "A README with a table, images and a fence",
  "viewer-html": "A hostile page in its frame, and its source",
  "viewer-notebook": "A notebook with every kind of output",
  "viewer-docx": "A word-processor document's first page",
  "viewer-pptx": "Slide cards, one hidden, with notes open",
  "viewer-errors": "Files the viewer refuses, cannot hold or cannot decode",
};

const ROOT = dir("beta");
const at = (rel: string) => `${ROOT}/${rel}`;
const fixture = (name: string) => ({ fixture: name });

const code = (head?: string): DemoFile => ({
  path: at("src/beta.ts"),
  kind: "code",
  language: "ts",
  source: { text: BETA.now },
  head,
});

const FILES: DemoFile[] = [
  {
    path: at("data/orders.csv"),
    kind: "table",
    source: { text: "" },
    bytes: 96_468_212,
    table: ORDERS,
  },
  {
    path: at("reports/ledger.xlsx"),
    kind: "table",
    source: fixture("gamma.xlsx"),
    table: WORKBOOK,
  },
  {
    path: at("assets/chart.png"),
    kind: "image",
    mediaType: "image/png",
    source: { drawn: [1600, 900] },
  },
  { path: at("assets/card.png"), kind: "image", mediaType: "image/png", source: fixture("nu.png") },
  {
    path: at("docs/manual.pdf"),
    kind: "pdf",
    mediaType: "application/pdf",
    source: fixture("iota.pdf"),
  },
  { path: at("README.md"), kind: "markdown", language: "md", source: { text: README } },
  { path: at("docs/guide.md"), kind: "markdown", language: "md", source: { text: GUIDE } },
  {
    path: at("docs/pipeline.png"),
    kind: "image",
    mediaType: "image/png",
    source: fixture("nu.png"),
  },
  {
    path: at("site/hostile.html"),
    kind: "html",
    language: "html",
    source: fixture("hostile.html"),
  },
  {
    path: at("copy/hostile.html"),
    kind: "html",
    language: "html",
    source: fixture("hostile.html"),
  },
  { path: at("notebooks/zeta.ipynb"), kind: "notebook", source: fixture("zeta.ipynb") },
  { path: at("docs/report.docx"), kind: "docx", source: fixture("eta.docx") },
  { path: at("slides/theta.pptx"), kind: "pptx", source: fixture("theta.pptx") },
  {
    path: at("vendor/outside.ts"),
    kind: "code",
    language: "ts",
    source: { text: "" },
    refusedLater: true,
  },
  {
    path: at("logs/build.log"),
    kind: "code",
    source: { text: "" },
    bytes: 2_400_000_000,
    tooLarge: true,
  },
  {
    path: at("assets/photo.heic"),
    kind: "image",
    mediaType: "image/heic",
    source: fixture("nu.heic"),
  },
];

const PICKS: Record<ViewerState, string[]> = {
  "viewer-code": [],
  "viewer-code-changes": ["src/beta.ts"],
  "viewer-diff-side": ["src/beta.ts"],
  "viewer-diff-inline": ["src/beta.ts"],
  "viewer-table": ["data/orders.csv"],
  "viewer-sheet": ["reports/ledger.xlsx"],
  "viewer-image": ["assets/chart.png", "assets/card.png"],
  "viewer-pdf": ["docs/manual.pdf"],
  "viewer-markdown": ["README.md"],
  "viewer-html": ["site/hostile.html", "copy/hostile.html"],
  "viewer-notebook": ["notebooks/zeta.ipynb"],
  "viewer-docx": ["docs/report.docx"],
  "viewer-pptx": ["slides/theta.pptx"],
  "viewer-errors": ["vendor/outside.ts", "logs/build.log", "assets/photo.heic"],
};

const SESSIONS = ["beta", "gamma", "delta"];

const BETA_CHAT = history(
  ready("beta"),
  { kind: "userPrompt", text: "Make the retry wait grow between tries." },
  {
    kind: "assistantMessage",
    messageId: "beta-1",
    blocks: [
      {
        type: "text",
        text: `The wait now doubles after each failed try; see src/beta.ts:${BETA.line}. The defaults allow five tries.`,
      },
    ],
  },
  { kind: "turnEnd", isError: false, durationMs: 2400 },
);

const fresh = (f: DemoFile): DemoFile =>
  f.table ? { ...f, table: { ...f.table, info: { ...f.table.info } } } : f;

export function viewerScene(
  state: ViewerState,
  base: Omit<DemoScene, "live" | "history" | "layout">,
): DemoScene {
  const picks = PICKS[state];
  const panes = SESSIONS.slice(0, Math.max(1, picks.length));
  const viewer: ViewerFake = {
    root: ROOT,
    files: [code(state === "viewer-code" ? BETA.now : BETA.head), ...FILES.map(fresh)],
    picks: picks.map(at),
  };
  return {
    ...base,
    files: [...base.files, at("src/beta.ts")],
    live: panes.map((name) => live(name, "ready")),
    history: Object.fromEntries(
      panes.map((name) => [`demo-${name}`, name === "beta" ? BETA_CHAT : history(ready(name))]),
    ),
    layout: {
      panes: panes.map((name) => ({ tabs: [chatTab(name)], active: chatTab(name) })),
      focus: 0,
    },
    viewer,
  };
}
