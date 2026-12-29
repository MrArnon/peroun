import { act, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { expect, vi } from "vitest";
import type { AgentEvent } from "../../src/agent-types";
import type {
  ChangedFile,
  ChangeList,
  DiffLine,
  FileDiff,
  Hunk,
  StatusEntry,
  StatusList,
} from "../../src/api";
import * as api from "../../src/api";
import ChangesView from "../../src/changes/ChangesView";
import * as scm from "../../src/changes/scmApi";
import { createChatStore } from "../../src/chat/sessionStore";
import * as editorApi from "../../src/editor/editorApi";

export const CWD = "/repo";

export const TOUCHED = [
  "beta.ts",
  "gamma.ts",
  "delta.ts",
  "epsilon.ts",
  "conflict.ts",
  "notes.txt",
  "image.png",
  "huge.json",
  "src/nested.ts",
];

export type GitStep = Awaited<ReturnType<typeof scm.gitStage>>;
export const DONE: GitStep = { kind: "done", summary: null, output: "" };
export const CANCELLED: GitStep = { kind: "cancelled" };

export const changed = (path: string, over: Partial<ChangedFile> = {}): ChangedFile => ({
  path,
  oldPath: null,
  status: "modified",
  additions: 1,
  deletions: 1,
  binary: false,
  ...over,
});

export const changes = (files: ChangedFile[]): ChangeList => ({
  repo: true,
  files,
  ignored: [],
  truncated: false,
});

export const entry = (path: string, over: Partial<StatusEntry> = {}): StatusEntry => ({
  path,
  oldPath: null,
  staged: null,
  unstaged: null,
  untracked: false,
  ignored: false,
  conflicted: false,
  ...over,
});

export const status = (entries: StatusEntry[]): StatusList => ({
  repo: true,
  branch: "fake-branch",
  entries,
  truncated: false,
});

const LINES: DiffLine[] = [
  { op: " ", text: "keep", oldNo: 1, newNo: 1 },
  { op: "-", text: "fake old line", oldNo: 2, newNo: null },
  { op: "+", text: "fake new line", oldNo: null, newNo: 2 },
];

export const HUNK_IDS = ["0000aaaa0000aaa1", "0000bbbb0000bbb2"];
export const HEADERS = ["@@ -1,2 +1,2 @@", "@@ -10,2 +10,2 @@"];

export const twoHunks = (): Hunk[] => [
  {
    oldStart: 1,
    oldLines: 2,
    newStart: 1,
    newLines: 2,
    header: HEADERS[0],
    lines: LINES,
    id: HUNK_IDS[0],
  },
  {
    oldStart: 10,
    oldLines: 2,
    newStart: 10,
    newLines: 2,
    header: HEADERS[1],
    lines: LINES.map((l) => ({
      ...l,
      oldNo: l.oldNo === null ? null : l.oldNo + 9,
      newNo: l.newNo === null ? null : l.newNo + 9,
    })),
    id: HUNK_IDS[1],
  },
];

export const fileDiff = (path: string, over: Partial<FileDiff> = {}): FileDiff => ({
  path,
  status: "modified",
  binary: false,
  tooLarge: false,
  hunks: twoHunks(),
  ...over,
});

export const state: { status: StatusList; changes: ChangeList } = {
  status: status([]),
  changes: changes([]),
};

export function resetMocks() {
  state.status = status([]);
  state.changes = changes([]);
  vi.mocked(api.gitChanges)
    .mockReset()
    .mockImplementation(() => Promise.resolve(state.changes));
  vi.mocked(api.gitFileDiff)
    .mockReset()
    .mockImplementation((_cwd, path) => Promise.resolve(fileDiff(path)));
  vi.mocked(api.resolvePath)
    .mockReset()
    .mockImplementation((cwd, path) => Promise.resolve(`${cwd}/${path}`));
  vi.mocked(api.openPath).mockReset().mockResolvedValue(undefined);
  vi.mocked(editorApi.gitStatus)
    .mockReset()
    .mockImplementation(() => Promise.resolve(state.status));
  vi.mocked(editorApi.gitFileDiffSide)
    .mockReset()
    .mockImplementation((_cwd, path) => Promise.resolve(fileDiff(path)));
  for (const fn of [
    scm.gitStage,
    scm.gitUnstage,
    scm.gitDiscard,
    scm.gitStageHunk,
    scm.gitUnstageHunk,
    scm.gitDiscardHunk,
  ]) {
    vi.mocked(fn as (...args: unknown[]) => Promise<GitStep>)
      .mockReset()
      .mockResolvedValue(DONE);
  }
}

function sessionStore(key: string) {
  const store = createChatStore();
  const event: AgentEvent = {
    kind: "assistantMessage",
    messageId: "m1",
    blocks: TOUCHED.map((p, i) => ({
      type: "toolUse" as const,
      id: `t${i}`,
      name: "Edit",
      input: { file_path: `${CWD}/${p}`, old_string: "x", new_string: "y" },
    })),
  };
  store.dispatch(key, event, 1);
  return store;
}

export function mount(key = "k-stage") {
  return render(<ChangesView sessionKey={key} cwd={CWD} store={sessionStore(key)} />);
}

const showGroup = () =>
  screen.queryByRole("radiogroup", { name: "Show" }) ??
  screen.queryByRole("group", { name: "Show" });

export const ALL = /^All$/;
export const STAGED = /^Staged\b/;
export const UNSTAGED = /^Not staged\b/;

export const radio = (name: RegExp) =>
  within(showGroup() as HTMLElement).getByRole("radio", { name });

export async function choose(name: RegExp) {
  await waitFor(() => expect(showGroup()).not.toBeNull());
  fireEvent.click(radio(name));
  await waitFor(() => expect(radio(name)).toBeChecked());
}

const MARK = /Added|Modified|Deleted|Renamed|Untracked|Type changed|In conflict/;

export const showButtons = () =>
  screen.queryAllByRole("button").filter((b) => MARK.test(b.textContent ?? ""));

export const showButton = (path: string) =>
  showButtons().find((b) => (b.textContent ?? "").includes(path));

export async function findShowButton(path: string) {
  await waitFor(() => expect(showButton(path)).toBeDefined());
  return showButton(path) as HTMLElement;
}

export async function findRow(path: string) {
  const show = await findShowButton(path);
  const li = show.closest("li");
  expect(li).not.toBeNull();
  const row = li as HTMLElement;
  fireEvent.mouseEnter(row);
  fireEvent.mouseOver(row);
  act(() => show.focus());
  return row;
}

export const hasAction = (row: HTMLElement, name: RegExp) =>
  within(row).queryAllByRole("button", { name }).length > 0;

export async function openDiff(path: string, header = HEADERS[0]) {
  fireEvent.click(await findShowButton(path));
  await screen.findByText(header, { exact: false });
}

export async function menuItems(row: HTMLElement) {
  const show = within(row)
    .getAllByRole("button")
    .find((b) => MARK.test(b.textContent ?? "")) as HTMLElement;
  fireEvent.contextMenu(show);
  const menu = await screen.findByRole("menu");
  return within(menu).getAllByRole("menuitem");
}

export const isHeld = (el: HTMLElement) =>
  el.getAttribute("aria-disabled") === "true" || (el as HTMLButtonElement).disabled;

export async function settle() {
  for (let i = 0; i < 5; i++) await act(async () => {});
}

export function deferred<T>() {
  let resolve!: (value: T) => void;
  const promise = new Promise<T>((res) => {
    resolve = res;
  });
  return { promise, resolve };
}
