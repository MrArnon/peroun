// @ts-expect-error the UI's types leave out Node.js
import { readdirSync, readFileSync } from "node:fs";
// @ts-expect-error the UI's types leave out Node.js
import { fileURLToPath } from "node:url";
import { act, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import type { ComponentType } from "react";
import { expect, vi } from "vitest";
import type { DiffLine, FileDiff, Hunk, TextContent, ViewerFile } from "../../src/api";
import * as api from "../../src/api";
import * as editorApi from "../../src/editor/editorApi";
import type { KindViewProps } from "../../src/viewer/types";
import * as viewerApi from "../../src/viewer/viewerApi";
import { gutter } from "../code-viewer/fixtures";

export type Change = NonNullable<Hunk["changes"]>[number];
export type FullHunk = Hunk & { changes: Change[] };
export type FullDiff = FileDiff & { hunks: FullHunk[] };
export type Outcome = Awaited<ReturnType<typeof viewerApi.viewerChangeRevert>>;
export type ReviewSession = ReturnType<NonNullable<KindViewProps["reviewSessions"]>>[number];
export type ViewProps = KindViewProps & { agentBusy?: boolean };

export const HASH = "fake-hash-shown-0001";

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

// Removed lines then the added lines after them, between unchanged lines; fake fingerprints.
export function changesOf(lines: DiffLine[]): Change[] {
  const out: Change[] = [];
  let i = 0;
  while (i < lines.length) {
    if (lines[i].op === " ") {
      i++;
      continue;
    }
    const index = i;
    const dels: DiffLine[] = [];
    const adds: DiffLine[] = [];
    while (i < lines.length && lines[i].op === "-") dels.push(lines[i++]);
    while (i < lines.length && lines[i].op === "+") adds.push(lines[i++]);
    const before = lines.slice(0, index);
    const lastOld = before.filter((l) => l.oldNo !== null).at(-1)?.oldNo ?? 0;
    const lastNew = before.filter((l) => l.newNo !== null).at(-1)?.newNo ?? 0;
    const oldStart = dels[0]?.oldNo ?? lastOld;
    const newStart = adds[0]?.newNo ?? lastNew;
    out.push({
      index,
      oldStart,
      newStart,
      removed: dels.length,
      added: adds.length,
      fingerprint: `fake-fp-${oldStart}-${newStart}-${dels.length}-${adds.length}`,
    });
  }
  return out;
}

export const hunk = (lines: DiffLine[], header = "@@ -1 +1 @@"): FullHunk => {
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
    changes: changesOf(lines),
  };
};

export const textOf = (lines: DiffLine[]) =>
  `${lines
    .filter((l) => l.newNo !== null)
    .map((l) => l.text)
    .join("\n")}\n`;

export const content = (text: string, over: Partial<TextContent> = {}): TextContent => ({
  text,
  encoding: "utf-8",
  crlf: false,
  hash: HASH,
  ...over,
});

let serial = 0;

// Each call names a new repository, so accept marks kept for the window never leak between tests.
export function repoFile(name = "alpha.txt", repoPath = `src/${name}`): ViewerFile {
  serial++;
  const cwd = `/fake/repo-${serial}`;
  return {
    id: `fake-view-${serial}`,
    path: `${cwd}/${repoPath}`,
    name,
    kind: "code",
    bytes: 100,
    modifiedMs: 1,
    mediaType: null,
    language: null,
    tooLarge: false,
    repo: { cwd, path: repoPath },
    relative: repoPath,
    quickLook: false,
  };
}

export const diff = <H extends Hunk>(
  file: ViewerFile,
  hunks: H[],
  over: Partial<Omit<FileDiff, "hunks">> = {},
): FileDiff & { hunks: H[] } => ({
  path: file.repo?.path ?? file.relative ?? "",
  status: "modified",
  binary: false,
  tooLarge: false,
  hunks,
  ...over,
});

export type HunkFixture = FullDiff & { reverts: { fingerprint: string; after: string }[] };

const HUNKS = new URL("../../../../fixtures/viewers-4b/hunks/", import.meta.url);

export const fixtureNames = (): string[] =>
  (readdirSync(fileURLToPath(HUNKS)) as string[])
    .filter((name) => name.endsWith(".json"))
    .map((name) => name.slice(0, -".json".length))
    .sort();

export const fixture = (name: string): HunkFixture =>
  JSON.parse(readFileSync(fileURLToPath(new URL(`${name}.json`, HUNKS)), "utf8"));

const fillers = Array.from({ length: 9 }, (_, i) => ctx(`filler ${i + 3}`, i + 4, i + 3));
const tails = Array.from({ length: 7 }, (_, i) => ctx(`tail ${i + 15}`, i + 14, i + 15));

// Two changes: "charlie gone" removed (old 3), and old 13 replaced by new lines 12 to 14.
export const MAIN: DiffLine[] = [
  ctx("alpha", 1, 1),
  ctx("bravo", 2, 2),
  del("charlie gone", 3),
  ...fillers,
  del("old twelve", 13),
  add("new twelve", 12),
  add("new thirteen", 13),
  add("new fourteen", 14),
  ...tails,
];
export const MAIN_HEADER = "@@ -1,20 +1,21 @@";

export const numbered = (count: number) =>
  `${Array.from({ length: count }, (_, i) => `line ${i + 1}`).join("\n")}\n`;

export const sessionIn = (cwd: string, n = 1): ReviewSession => ({
  key: `fake-session-${n}`,
  title: `Fake session ${n}`,
  agentName: `fake-agent-${n}`,
  cwd,
});

export const viewProps = (file: ViewerFile, over: Partial<ViewProps> = {}): ViewProps => ({
  file,
  line: null,
  mode: "file",
  cwd: file.repo?.cwd ?? "/fake/project",
  visible: true,
  reloadKey: 0,
  openFile: () => {},
  agentBusy: false,
  sendToSession: vi.fn(),
  reviewSessions: vi.fn(() => []),
  ...over,
});

// Imported only after the test file's mocks are registered.
export async function mount(file: ViewerFile, over: Partial<ViewProps> = {}) {
  const CodeView = (await import("../../src/viewer/code/CodeView"))
    .default as ComponentType<KindViewProps>;
  let current = viewProps(file, over);
  const view = render(<CodeView {...(current as KindViewProps)} />);
  return {
    ...view,
    props: current,
    rerender: (next: Partial<ViewProps>) => {
      current = { ...current, ...next };
      view.rerender(<CodeView {...(current as KindViewProps)} />);
    },
  };
}

export async function flush() {
  await act(async () => {
    for (let i = 0; i < 5; i++) await new Promise((resolve) => setTimeout(resolve, 0));
  });
}

export function installClipboard() {
  const writeText = vi.fn().mockResolvedValue(undefined);
  Object.defineProperty(navigator, "clipboard", { configurable: true, value: { writeText } });
  return writeText;
}

// The deepest elements holding the text: exact matches first, then any that contain it.
export function textCells(text: string): HTMLElement[] {
  const all = [...document.body.querySelectorAll<HTMLElement>("*")];
  const deepest = (keep: (el: HTMLElement) => boolean) =>
    all.filter((el) => keep(el) && ![...el.children].some((c) => keep(c as HTMLElement)));
  const exact = deepest((el) => el.textContent === text);
  return exact.length > 0 ? exact : deepest((el) => (el.textContent ?? "").includes(text));
}

export async function textCell(text: string, nth = 0): Promise<HTMLElement> {
  let found: HTMLElement | undefined;
  await waitFor(() => {
    found = textCells(text)[nth];
    expect(found, `no element shows "${text}"`).toBeDefined();
  });
  return found as HTMLElement;
}

export function hover(el: Element) {
  fireEvent.mouseEnter(el);
  fireEvent.mouseMove(el);
}

const COMMENT = /^Comment\b/;

// The Comment button nearest to an element, searching outwards from it.
export function commentButtonNear(el: Element): HTMLElement | null {
  for (let at: Element | null = el; at && at !== document.body; at = at.parentElement) {
    const found = within(at as HTMLElement).queryAllByRole("button", { name: COMMENT });
    if (found.length > 0) return found[0];
  }
  return null;
}

export async function openComment(text: string, nth = 0): Promise<HTMLElement> {
  const cell = await textCell(text, nth);
  hover(cell);
  let button: HTMLElement | null = null;
  await waitFor(() => {
    button = commentButtonNear(cell);
    expect(button, `no Comment button by "${text}"`).not.toBeNull();
  });
  fireEvent.click(button as unknown as HTMLElement);
  return screen.findByRole("form");
}

export const field = (form: HTMLElement) => within(form).getByRole("textbox");

export function submit(form: HTMLElement) {
  fireEvent.click(within(form).getByRole("button", { name: /^(Add|Save)$/ }));
}

export function write(form: HTMLElement, note: string) {
  fireEvent.change(field(form), { target: { value: note } });
}

export const cards = (): HTMLElement[] =>
  screen
    .queryAllByRole("listitem")
    .filter((li) => within(li).queryByRole("button", { name: "Edit" }) !== null);

export async function addComment(text: string, note: string, nth = 0) {
  const before = cards().length;
  const form = await openComment(text, nth);
  write(form, note);
  submit(form);
  await waitFor(() => expect(cards()).toHaveLength(before + 1));
  await waitFor(() => expect(screen.queryByRole("form")).toBeNull());
}

export function gutterCell(n: number): HTMLElement {
  const cell = gutter(document.body, n);
  if (!cell) throw new Error(`no gutter number ${n}`);
  return cell as HTMLElement;
}

export function press(el: Element, opts: { shiftKey?: boolean } = {}) {
  fireEvent.mouseDown(el, opts);
  fireEvent.mouseUp(el, opts);
  fireEvent.click(el, opts);
}

// Selects whole lines in the gutter: a click on the first, Shift+click on the last.
export async function selectLines(first: number, last: number): Promise<HTMLElement> {
  press(gutterCell(first));
  press(gutterCell(last), { shiftKey: true });
  let button: HTMLElement | null = null;
  await waitFor(() => {
    button = commentButtonNear(gutterCell(last)) ?? commentButtonNear(gutterCell(first));
    expect(button, "no Comment button on the selection").not.toBeNull();
  });
  return button as unknown as HTMLElement;
}

// Gives line n's gutter the focus and answers the element its keys go to.
export function focusLine(n: number): HTMLElement {
  const cell = gutterCell(n);
  const focusable =
    cell.closest<HTMLElement>("[tabindex]") ?? cell.querySelector<HTMLElement>("[tabindex]");
  if (focusable) {
    act(() => focusable.focus());
    fireEvent.focus(focusable);
  } else {
    press(cell);
  }
  const active = document.activeElement as HTMLElement | null;
  return active && active !== document.body ? active : cell;
}

export const key = (el: Element, letter: string) =>
  fireEvent.keyDown(el, { key: letter, code: `Key${letter.toUpperCase()}` });

export const reviewBar = (): HTMLElement | null =>
  screen.queryAllByRole("toolbar").find((t) => /\d+ comments?\b/.test(t.textContent ?? "")) ?? null;

export async function bar(): Promise<HTMLElement> {
  let found: HTMLElement | null = null;
  await waitFor(() => {
    found = reviewBar();
    expect(found, "no review bar").not.toBeNull();
  });
  return found as unknown as HTMLElement;
}

export async function copyReview(writeText: ReturnType<typeof installClipboard>) {
  const calls = writeText.mock.calls.length;
  fireEvent.click(within(await bar()).getByRole("button", { name: "Copy" }));
  await waitFor(() => expect(writeText.mock.calls.length).toBe(calls + 1));
  return writeText.mock.calls.at(-1)?.[0] as string;
}

export const isOff = (el: HTMLElement) =>
  (el as HTMLButtonElement).disabled || el.getAttribute("aria-disabled") === "true";

export function tooltipOf(el: HTMLElement): string {
  const described = (el.getAttribute("aria-describedby") ?? "")
    .split(/\s+/)
    .map((id) => (id ? (document.getElementById(id)?.textContent ?? "") : ""))
    .join(" ")
    .trim();
  return [el.getAttribute("title") ?? "", described].filter(Boolean).join(" ");
}

export const isAccepted = (el: Element) =>
  el.classList.contains("accepted") || el.closest(".accepted") !== null;

export const acceptButtons = () => screen.queryAllByRole("button", { name: /^Accept change\b/ });
export const rejectButtons = () => screen.queryAllByRole("button", { name: /^Reject change\b/ });

export async function changeButtons(kind: "Accept" | "Reject", count: number) {
  const find = kind === "Accept" ? acceptButtons : rejectButtons;
  await waitFor(() => expect(find()).toHaveLength(count));
  return find();
}

export const addedRows = () => [...document.querySelectorAll(".diff-add")];
export const removedRows = () => [...document.querySelectorAll(".diff-del")];
export const rowWith = (text: string, rows: Element[]) => {
  const row = rows.find((r) => (r.textContent ?? "").includes(text));
  if (!row) throw new Error(`no tinted row with ${text}`);
  return row;
};

export const bodyText = () => document.body.textContent ?? "";

// The text and both diffs answer one whole-file hunk of these lines.
export function answerWith(
  file: ViewerFile,
  lines: DiffLine[],
  text: Partial<TextContent> = {},
  header = MAIN_HEADER,
) {
  const answer = diff(file, [hunk(lines, header)]);
  vi.mocked(viewerApi.viewerText).mockResolvedValue(content(textOf(lines), text));
  vi.mocked(viewerApi.gitFileDiffFull).mockResolvedValue(answer);
  vi.mocked(api.gitFileDiff).mockResolvedValue(answer);
  return answer;
}

export function answerFixture(file: ViewerFile, name: string, text: Partial<TextContent> = {}) {
  const loaded = fixture(name);
  const lines = loaded.hunks.flatMap((h) => h.lines);
  const answer: FileDiff = { ...diff(file, loaded.hunks), status: loaded.status };
  vi.mocked(viewerApi.viewerText).mockResolvedValue(content(textOf(lines), text));
  vi.mocked(viewerApi.gitFileDiffFull).mockResolvedValue(answer);
  vi.mocked(api.gitFileDiff).mockResolvedValue(answer);
  return loaded;
}

export function resetMocks() {
  localStorage.clear();
  vi.mocked(viewerApi.viewerStat).mockReset().mockResolvedValue(null);
  vi.mocked(viewerApi.viewerText).mockReset();
  vi.mocked(viewerApi.gitFileDiffFull).mockReset();
  vi.mocked(viewerApi.viewerChangeRevert).mockReset();
  vi.mocked(api.gitFileDiff).mockReset();
  vi.mocked(editorApi.editorSave).mockReset();
  for (const [name, value] of Object.entries(api)) {
    if (/^agent/.test(name) && vi.isMockFunction(value)) value.mockReset();
  }
}

export const agentCalls = () =>
  Object.entries(api)
    .filter(([name, value]) => /^agent/.test(name) && vi.isMockFunction(value))
    .flatMap(([name, value]) => (vi.isMockFunction(value) ? value.mock.calls : []).map(() => name));

export async function waitForRows(count: number) {
  await waitFor(() => expect(addedRows().length + removedRows().length).toBe(count));
}
