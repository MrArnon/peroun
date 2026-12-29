import { render } from "@testing-library/react";
import type { ComponentType } from "react";
import type { DiffLine, FileDiff, Hunk, ViewerFile } from "../../../src/api";
import type { KindViewProps } from "../../../src/viewer/types";

export const REPO = { cwd: "/fake/repo", path: "src/alpha.txt" };

export const file = (over: Partial<ViewerFile> = {}): ViewerFile => ({
  id: "fake-id-1",
  path: "/fake/repo/src/alpha.txt",
  name: "alpha.txt",
  kind: "code",
  bytes: 100,
  modifiedMs: 1,
  mediaType: null,
  language: null,
  tooLarge: false,
  repo: REPO,
  relative: "src/alpha.txt",
  quickLook: false,
  ...over,
});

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

export const textOf = (lines: DiffLine[]) =>
  `${lines
    .filter((l) => l.newNo !== null)
    .map((l) => l.text)
    .join("\n")}\n`;

export const props = (over: Partial<KindViewProps> = {}): KindViewProps => ({
  file: file(),
  line: null,
  mode: "file",
  cwd: "/fake/repo",
  visible: true,
  reloadKey: 0,
  openFile: () => {},
  ...over,
});

// Imported only after the test file's mocks are registered.
export async function codeView(): Promise<ComponentType<KindViewProps>> {
  return (await import("../../../src/viewer/code/CodeView")).default;
}

export async function mount(over: Partial<KindViewProps> = {}) {
  const CodeView = await codeView();
  const p = props(over);
  const view = render(<CodeView {...p} />);
  return {
    ...view,
    rerender: (next: Partial<KindViewProps>) => view.rerender(<CodeView {...p} {...next} />),
  };
}

export const tinted = () => [...document.querySelectorAll(".diff-add, .diff-del")];
export const addedRows = () => [...document.querySelectorAll(".diff-add")];
export const removedRows = () => [...document.querySelectorAll(".diff-del")];
export const rowWith = (text: string, rows: Element[] = tinted()) => {
  const row = rows.find((r) => (r.textContent ?? "").includes(text));
  if (!row) throw new Error(`no tinted row with ${text}`);
  return row;
};
export const precedes = (a: Node, b: Node) =>
  (a.compareDocumentPosition(b) & Node.DOCUMENT_POSITION_FOLLOWING) !== 0;
export const plainLines = (text: string) =>
  Promise.resolve(text.split("\n").map((t) => [{ text: t, type: null }]));

// Old: alpha bravo charlie delta echo foxtrot golf; new: alpha inserted bravo charlie' delta foxtrot.
export const mixed: DiffLine[] = [
  ctx("alpha", 1, 1),
  add("inserted fresh row", 2),
  ctx("bravo", 2, 3),
  del("charlie one", 3),
  add("charlie two", 4),
  ctx("delta", 4, 5),
  del("echo gone", 5),
  ctx("foxtrot", 6, 6),
  del("golf tail", 7),
];
