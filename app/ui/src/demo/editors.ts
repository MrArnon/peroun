import {
  COMPLETIONS,
  DIAGNOSTICS,
  GAMMA,
  HOVER,
  LANGUAGES,
  NOTES,
  OTHER,
  OUTSIDE,
  ROOT,
  SEARCH,
  STAGED,
  STATUS,
  TREE,
  TS_SERVER,
} from "./editorTexts";
import type { EditorFake } from "./fakeEditor";
import type { DemoFile } from "./fakeViewer";
import { chatTab, history, live, ready } from "./parts";
import type { DemoScene } from "./scenes";
import { BETA } from "./viewerTexts";

/** Scenes of the editor, the Files, Search and Changes views, and quick open. */
export const EDITOR_STATES = [
  "editor",
  "editor-conflict",
  "editor-read-only",
  "editor-language",
  "editor-consent",
  "editor-unsaved",
  "files",
  "quick-open",
  "search",
  "changes-staged",
  "language-settings",
] as const;
export type EditorState = (typeof EDITOR_STATES)[number];

export const EDITOR_TITLES: Record<EditorState, string> = {
  editor: "Editing with a selection, unsaved lines beside git's marks, and the status strip",
  "editor-conflict": "The file changed on disk under unsaved text, with the changes open",
  "editor-read-only": "A file with unreadable characters and one outside every folder",
  "editor-language": "Diagnostics, a hover and the completion list",
  "editor-consent": "Language features waiting for consent, and a server indexing",
  "editor-unsaved": "Quitting with two unsaved files",
  files: "Files: folders, git marks, ignored folders and a file not saved",
  "quick-open": "Quick open with five matches",
  search: "Search with its toggles, two files of results and the cap",
  "changes-staged": "Changes on Staged, with counts and a staged diff",
  "language-settings": "Settings: language servers found and not found, and two folders",
};

const at = (rel: string) => `${ROOT}/${rel}`;
export const BETA_PATH = at("src/beta.ts");
export const GAMMA_PATH = at("src/gamma.ts");
export const LEGACY_PATH = at("data/legacy.txt");
export const PYTHON_PATH = `${OTHER}/app/main.py`;

const FIXTURES = import.meta.glob<string>(
  [
    "../../../../fixtures/editor/text/invalid-utf8.txt",
    "../../../../fixtures/editor/lsp/python/main.py",
  ],
  { query: "?raw", import: "default" },
);
const fixture = (name: string) => () => {
  const load = FIXTURES[`../../../../fixtures/editor/${name}`];
  if (!load) throw new Error(`demo: no fixture ${name}`);
  return load();
};

const code = (path: string, text: string, language: string, head?: string): DemoFile => ({
  path,
  kind: "code",
  language,
  source: { text },
  head,
});

const FILES: DemoFile[] = [
  code(BETA_PATH, BETA.now, "ts", BETA.head),
  code(GAMMA_PATH, GAMMA, "ts", GAMMA),
  { ...code(LEGACY_PATH, "", "txt"), bytes: 31 },
  code(OUTSIDE, NOTES, "ts"),
  { ...code(PYTHON_PATH, "", "py"), bytes: 33 },
];

const LOSSY = "Some characters could not be read; editing is off so the file is not damaged";
const OUTSIDE_LINE = "This file is outside the folders Peroun knows; it opens read-only";

const server = (folder: string, group: string, program: string) => ({
  group,
  folder,
  root: folder,
  progress: null,
  program,
});

const SERVERS: Partial<Record<EditorState, EditorFake["servers"]>> = {
  "editor-language": { [BETA_PATH]: { ...server(ROOT, "typescript", TS_SERVER), state: "ready" } },
  "editor-consent": {
    [BETA_PATH]: { ...server(ROOT, "typescript", TS_SERVER), state: "consent" },
    [PYTHON_PATH]: {
      ...server(OTHER, "python", "/usr/local/bin/demo-py-server"),
      state: "indexing",
      progress: 40,
    },
  },
};

const FOLDERS: Partial<Record<EditorState, string[]>> = {
  "editor-language": [ROOT],
  "editor-consent": [OTHER],
  "language-settings": [ROOT, OTHER],
};

const PICKS: Record<EditorState, string[]> = {
  editor: [BETA_PATH],
  "editor-conflict": [BETA_PATH],
  "editor-read-only": [LEGACY_PATH, OUTSIDE],
  "editor-language": [BETA_PATH],
  "editor-consent": [BETA_PATH, PYTHON_PATH],
  "editor-unsaved": [BETA_PATH, GAMMA_PATH],
  files: [BETA_PATH],
  "quick-open": [],
  search: [],
  "changes-staged": [],
  "language-settings": [],
};

const SESSIONS = ["beta", "gamma"];

const BETA_CHAT = history(
  ready("beta"),
  { kind: "userPrompt", text: "Make the retry wait grow between tries." },
  {
    kind: "assistantMessage",
    messageId: "beta-1",
    blocks: [{ type: "text", text: "The wait now doubles after each failed try." }],
  },
  { kind: "turnEnd", isError: false, durationMs: 2400 },
);

export function editorScene(
  state: EditorState,
  base: Omit<DemoScene, "live" | "history" | "layout">,
): DemoScene {
  const picks = PICKS[state];
  const panes = SESSIONS.slice(0, Math.max(1, picks.length));
  const editor: EditorFake = {
    viewer: { root: ROOT, files: FILES, picks: [...picks] },
    tree: TREE,
    status: STATUS,
    staged: STAGED,
    search: SEARCH,
    languages: LANGUAGES,
    folders: FOLDERS[state] ?? [],
    load: {
      [LEGACY_PATH]: fixture("text/invalid-utf8.txt"),
      [PYTHON_PATH]: fixture("lsp/python/main.py"),
    },
    fixed: {
      [LEGACY_PATH]: { encoding: "lossy", line: LOSSY },
      [OUTSIDE]: { encoding: "utf-8", line: OUTSIDE_LINE },
    },
    servers: SERVERS[state],
    diagnostics: state === "editor-language" ? { [BETA_PATH]: DIAGNOSTICS } : undefined,
    hover: HOVER,
    completions: COMPLETIONS,
  };
  return {
    ...base,
    files: [...base.files, BETA_PATH],
    live: panes.map((name) => live(name, "ready")),
    history: Object.fromEntries(
      panes.map((name) => [`demo-${name}`, name === "beta" ? BETA_CHAT : history(ready(name))]),
    ),
    layout: {
      panes: panes.map((name) => ({ tabs: [chatTab(name)], active: chatTab(name) })),
      focus: 0,
    },
    editor,
  };
}
