import { EditorView as LibraryView } from "@codemirror/view";
import { act, render, screen, waitFor } from "@testing-library/react";
import { expect, type Mock, vi } from "vitest";
import type {
  CompletionItem,
  EditorText,
  LanguageInfo,
  LspDoc,
  ServerState,
  ServerStatus,
  ViewerFile,
} from "../../src/api";
import { dirtyPaths, drop } from "../../src/editor/dirty";
import * as api from "../../src/editor/editorApi";
import type { EditorProps } from "../../src/editor/types";
import { awaitLibrary } from "../helpers/editor";
import { EDITOR_API_NAMES, events, never } from "./mocks";

export const FOLDER = "/fake/project";
export const PROGRAM = "/fake/bin/fake-pyls";
export const DOC_ID = "fake-doc-1";
export const TEXT = "alpha beta\ngamma delta\n";

export const fakeFile = (over: Partial<ViewerFile> = {}): ViewerFile => ({
  id: "fake-view-1",
  path: `${FOLDER}/sample.py`,
  name: "sample.py",
  kind: "code",
  bytes: 100,
  modifiedMs: 1,
  mediaType: null,
  language: "py",
  tooLarge: false,
  repo: null,
  relative: "sample.py",
  quickLook: false,
  ...over,
});

export const editorText = (text: string, over: Partial<EditorText> = {}): EditorText => ({
  text,
  encoding: "utf-8",
  lineEnds: "lf",
  base: { hash: "fake-hash-1", bytes: text.length, modifiedMs: 1 },
  writable: true,
  readOnly: null,
  ...over,
});

export const status = (state: ServerState, over: Partial<ServerStatus> = {}): ServerStatus => ({
  group: "python",
  folder: FOLDER,
  root: FOLDER,
  state,
  message: null,
  progress: null,
  program: PROGRAM,
  ...over,
});

export const lspDoc = (state: ServerState, over: Partial<ServerStatus> = {}): LspDoc => ({
  docId: DOC_ID,
  status: status(state, over),
});

export const language = (over: Partial<LanguageInfo> = {}): LanguageInfo => ({
  group: "python",
  name: "Python",
  programs: ["fake-pyls"],
  found: PROGRAM,
  chosen: null,
  hint: "fake-install fake-pyls",
  ...over,
});

export const item = (over: Partial<CompletionItem> = {}): CompletionItem => ({
  label: "fake_alpha",
  kind: "function",
  detail: "fake detail alpha",
  documentation: null,
  insert: "fake_alpha",
  snippet: false,
  range: null,
  sortText: null,
  filterText: null,
  index: 0,
  ...over,
});

export const mocked = (name: (typeof EDITOR_API_NAMES)[number]) =>
  (api as unknown as Record<string, Mock>)[name];

export function resetApi(): void {
  // An earlier test's typed text would come back as a parked editor for the same path.
  for (const path of dirtyPaths()) drop(path);
  for (const name of EDITOR_API_NAMES) mocked(name).mockReset().mockImplementation(never);
  mocked("lspOpen").mockResolvedValue(lspDoc("starting"));
  mocked("lspChange").mockResolvedValue({ resync: false });
  mocked("lspSave").mockResolvedValue(undefined);
  mocked("lspClose").mockResolvedValue(undefined);
  mocked("lspHover").mockResolvedValue(null);
  mocked("lspDefinition").mockResolvedValue([]);
  mocked("lspComplete").mockResolvedValue({ items: [], incomplete: false });
  mocked("lspRestart").mockResolvedValue(lspDoc("starting"));
  mocked("lspOutput").mockResolvedValue("");
  mocked("lspLanguages").mockResolvedValue([language()]);
  mocked("lspFolders").mockResolvedValue([]);
  mocked("lspSetFolder").mockResolvedValue(undefined);
  mocked("lspPickProgram").mockResolvedValue(null);
  mocked("lspClearProgram").mockResolvedValue(undefined);
}

type Mount = { text?: string; open?: Partial<EditorText>; file?: Partial<ViewerFile> };

export async function mountEditor(opts: Mount = {}, over: Partial<EditorProps> = {}) {
  const file = fakeFile(opts.file);
  mocked("editorOpen").mockResolvedValue(editorText(opts.text ?? TEXT, opts.open));
  const props: EditorProps = {
    path: file.path,
    file,
    line: null,
    column: null,
    cwd: FOLDER,
    visible: true,
    reloadKey: 0,
    agentBusy: false,
    openFile: vi.fn(),
    onMode: vi.fn(),
    gone: false,
    ...over,
  };
  const Editor = (await import("../../src/editor/EditorView")).default;
  const result = render(<Editor {...props} />);
  await awaitLibrary();
  const dom = await waitFor(() => {
    const found = result.container.querySelector<HTMLElement>(".cm-editor");
    expect(found).not.toBeNull();
    return found as HTMLElement;
  });
  const view = LibraryView.findFromDOM(dom);
  if (!view) throw new Error("no editor view in the editor element");
  return { ...result, view, props, file, Editor };
}

export function emit(event: string, payload: unknown): void {
  for (const handler of [...(events.get(event) ?? [])]) handler({ event, id: 0, payload });
}

export function typeText(view: LibraryView, text: string, at = view.state.selection.main.head) {
  act(() => {
    view.dispatch({
      changes: { from: at, insert: text },
      selection: { anchor: at + text.length },
      userEvent: "input.type",
    });
  });
}

// The deepest status region whose text matches: the server item sits inside the status strip.
export function statusWith(pattern: RegExp): HTMLElement | null {
  const found = screen.queryAllByRole("status").filter((el) => pattern.test(el.textContent ?? ""));
  return found.at(-1) ?? null;
}

export async function findStatus(pattern: RegExp): Promise<HTMLElement> {
  return waitFor(() => {
    const found = statusWith(pattern);
    expect(found).not.toBeNull();
    return found as HTMLElement;
  });
}

// Repeats a call until the language glue has answered it through `mock` once.
export async function untilCalled(call: () => unknown, mock: Mock): Promise<void> {
  await waitFor(async () => {
    if (mock.mock.calls.length === 0) await act(async () => void (await call()));
    expect(mock).toHaveBeenCalled();
  });
}

export const offset = (view: LibraryView, line: number, character: number) =>
  view.state.doc.line(line + 1).from + character;

export const pause = (ms: number) =>
  act(() => new Promise<void>((resolve) => setTimeout(resolve, ms)));
