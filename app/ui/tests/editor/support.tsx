import { EditorView } from "@codemirror/view";
import { act, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import type { ComponentType } from "react";
import { expect, vi } from "vitest";
import type { DiffLine, EditBase, EditorText, FileDiff, Hunk, ViewerFile } from "../../src/api";
import * as api from "../../src/api";
import * as dirty from "../../src/editor/dirty";
import * as editorApi from "../../src/editor/editorApi";
import type { EditorProps } from "../../src/editor/types";
import { tokenize } from "../../src/viewer/tokens/tokenize";
import * as viewerApi from "../../src/viewer/viewerApi";
import { awaitLibrary, stubLayout } from "../helpers/editor";

export const PATH = "/fake/project/sample.ts";
export const REPO = { cwd: "/fake/repo", path: "src/alpha.txt" };
export const BASE: EditBase = { hash: "fake-hash-base", bytes: 4, modifiedMs: 1_000 };
export const SAVED: EditBase = { hash: "fake-hash-saved", bytes: 6, modifiedMs: 2_000 };
export const DISK: EditBase = { hash: "fake-hash-disk", bytes: 9, modifiedMs: 3_000 };

export const stampOf = (base: EditBase) => ({ bytes: base.bytes, modifiedMs: base.modifiedMs });

export const fakeFile = (over: Partial<ViewerFile> = {}): ViewerFile => ({
  id: "fake-edit-1",
  path: PATH,
  name: "sample.ts",
  kind: "code",
  bytes: 4,
  modifiedMs: 1_000,
  mediaType: null,
  language: "ts",
  tooLarge: false,
  repo: null,
  relative: "sample.ts",
  quickLook: false,
  ...over,
});

export const repoFile = (over: Partial<ViewerFile> = {}): ViewerFile =>
  fakeFile({
    id: "fake-edit-repo",
    path: "/fake/repo/src/alpha.txt",
    name: "alpha.txt",
    language: null,
    repo: REPO,
    relative: "src/alpha.txt",
    ...over,
  });

export const editorText = (text: string, over: Partial<EditorText> = {}): EditorText => ({
  text,
  encoding: "utf-8",
  lineEnds: "lf",
  base: BASE,
  writable: true,
  readOnly: null,
  ...over,
});

export const props = (over: Partial<EditorProps> = {}): EditorProps => {
  const file = "file" in over ? (over.file ?? null) : fakeFile();
  return {
    path: file?.path ?? PATH,
    file,
    line: null,
    column: null,
    cwd: "/fake/project",
    visible: true,
    reloadKey: 0,
    agentBusy: false,
    openFile: vi.fn(),
    onMode: vi.fn(),
    gone: false,
    ...over,
  };
};

export const ctx = (text: string, oldNo: number, newNo: number): DiffLine => ({
  op: " ",
  text,
  oldNo,
  newNo,
});
export const del = (text: string, oldNo: number): DiffLine => ({
  op: "-",
  text,
  oldNo,
  newNo: null,
});
export const add = (text: string, newNo: number): DiffLine => ({
  op: "+",
  text,
  oldNo: null,
  newNo,
});

export const hunk = (lines: DiffLine[], header = "@@ -1 +1 @@"): Hunk => {
  const olds = lines.filter((l) => l.oldNo !== null).map((l) => l.oldNo as number);
  const news = lines.filter((l) => l.newNo !== null).map((l) => l.newNo as number);
  return {
    id: "0000000000000000",
    oldStart: olds.length > 0 ? Math.min(...olds) : 0,
    oldLines: olds.length,
    newStart: news.length > 0 ? Math.min(...news) : 0,
    newLines: news.length,
    header,
    lines,
  };
};

export const diff = (hunks: Hunk[], over: Partial<FileDiff> = {}): FileDiff => ({
  path: REPO.path,
  status: "modified",
  binary: false,
  tooLarge: false,
  hunks,
  ...over,
});

export const plainTokens = (text: string) =>
  text.split("\n").map((line) => [{ text: line, type: null }]);

const resolvedDefaults = (module: Record<string, unknown>) => {
  for (const value of Object.values(module)) {
    if (vi.isMockFunction(value)) value.mockReset().mockResolvedValue(undefined);
  }
};

export function resetMocks() {
  localStorage.clear();
  resolvedDefaults(editorApi as unknown as Record<string, unknown>);
  resolvedDefaults(viewerApi as unknown as Record<string, unknown>);
  vi.mocked(editorApi.editorOpen).mockResolvedValue(editorText("a\nb\n"));
  vi.mocked(editorApi.editorSave).mockResolvedValue({ kind: "saved", base: SAVED });
  vi.mocked(editorApi.editorCompare).mockResolvedValue(diff([]));
  vi.mocked(viewerApi.viewerStat).mockResolvedValue(stampOf(BASE));
  vi.mocked(viewerApi.gitFileDiffFull).mockResolvedValue(diff([]));
  vi.mocked(api.viewerOpen)
    .mockReset()
    .mockResolvedValue(fakeFile({ id: "fake-edit-fresh" }));
  vi.mocked(api.viewerClose).mockReset().mockResolvedValue(undefined);
  vi.mocked(tokenize)
    .mockReset()
    .mockImplementation((text: string) => Promise.resolve(plainTokens(text)));
  for (const fn of [dirty.setDirty, dirty.registerEditor, dirty.park, dirty.unpark, dirty.drop]) {
    vi.mocked(fn).mockClear();
  }
  Object.defineProperty(navigator, "clipboard", {
    configurable: true,
    value: { writeText: vi.fn().mockResolvedValue(undefined) },
  });
}

export function forgetEditors() {
  for (const path of dirty.dirtyPaths()) dirty.drop(path);
  dirty.drop(PATH);
  dirty.drop(repoFile().path);
}

let Editor: ComponentType<EditorProps> | null = null;

// Imported only after the test file's mocks are registered.
export async function editorComponent(): Promise<ComponentType<EditorProps>> {
  Editor ??= (await import("../../src/editor/EditorView")).default;
  return Editor;
}

export function cm(): EditorView {
  const dom = document.querySelector(".cm-editor");
  const view = dom ? EditorView.findFromDOM(dom as HTMLElement) : null;
  if (!view) throw new Error("no editor in the document");
  return view;
}

export const docText = () => cm().state.doc.toString();

export async function flush() {
  await act(async () => {
    for (let i = 0; i < 5; i++) await new Promise((resolve) => setTimeout(resolve, 0));
  });
}

type Mounted = Omit<ReturnType<typeof render>, "rerender"> & {
  props: EditorProps;
  rerender: (next: Partial<EditorProps>) => void;
};

// `until`: the document text to wait for; `library: false` waits for nothing.
export async function mount(
  over: Partial<EditorProps> = {},
  opts: { until?: string; library?: boolean } = {},
): Promise<Mounted> {
  stubLayout();
  const View = await editorComponent();
  let current = props(over);
  const view = render(<View {...current} />);
  if (opts.library !== false) {
    await act(async () => {
      await awaitLibrary();
    });
    await waitFor(() => expect(document.querySelector(".cm-editor")).not.toBeNull());
    if (opts.until !== undefined) {
      const until = opts.until;
      await waitFor(() => expect(docText()).toBe(until));
    }
  }
  return {
    ...view,
    props: current,
    rerender: (next: Partial<EditorProps>) => {
      current = { ...current, ...next };
      view.rerender(<View {...current} />);
    },
  };
}

export function edit(insert: string, at?: number) {
  act(() => {
    const view = cm();
    view.dispatch({
      changes: { from: at ?? view.state.doc.length, insert },
      userEvent: "input.type",
    });
  });
}

export function handle(path = PATH) {
  const found = dirty.editorFor(path);
  if (!found) throw new Error(`no editor registered for ${path}`);
  return found;
}

export async function save(path = PATH): Promise<boolean> {
  let saved = false;
  await act(async () => {
    saved = await handle(path).save();
  });
  return saved;
}

export const statusStrip = (): HTMLElement => {
  const found = screen.queryAllByRole("status").find((el) => /Ln \d/.test(el.textContent ?? ""));
  if (!found) throw new Error("no status strip");
  return found;
};

export async function stripText(): Promise<string> {
  await waitFor(() => expect(statusStrip()).toBeInTheDocument());
  return statusStrip().textContent ?? "";
}

export async function alertWith(text: string): Promise<HTMLElement> {
  let found: HTMLElement | undefined;
  await waitFor(() => {
    found = screen.queryAllByRole("alert").find((el) => (el.textContent ?? "").includes(text));
    expect(found).toBeDefined();
  });
  return found as HTMLElement;
}

export const queryAlertWith = (text: string) =>
  screen.queryAllByRole("alert").find((el) => (el.textContent ?? "").includes(text)) ?? null;

export async function dialogWith(text: string): Promise<HTMLElement> {
  const question = await screen.findByText(text);
  const box = question.closest<HTMLElement>('[role="alertdialog"], [role="dialog"]');
  if (!box) throw new Error(`"${text}" is not inside a dialog`);
  return box;
}

export function confirmIn(box: HTMLElement) {
  const button = within(box)
    .getAllByRole("button")
    .find((b) => !/^cancel$/i.test(b.textContent?.trim() ?? ""));
  if (!button) throw new Error("the dialog has no confirming button");
  fireEvent.click(button);
}

export function cancelIn(box: HTMLElement) {
  fireEvent.click(within(box).getByRole("button", { name: /^cancel$/i }));
}

export const button = (name: string | RegExp, root: HTMLElement = document.body) =>
  within(root).getByRole("button", { name });
