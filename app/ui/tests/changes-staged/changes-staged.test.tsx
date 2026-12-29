import { act, cleanup, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import type { AgentEvent } from "../../src/agent-types";
import type {
  ChangedFile,
  ChangeList,
  DiffLine,
  FileDiff,
  StatusEntry,
  StatusList,
} from "../../src/api";
import * as api from "../../src/api";
import ChangesView from "../../src/changes/ChangesView";
import { countsOf, rowsFor } from "../../src/changes/sides";
import { createChatStore } from "../../src/chat/sessionStore";
import { setDirty } from "../../src/editor/dirty";
import * as editorApi from "../../src/editor/editorApi";

vi.mock("../../src/api", () => ({
  gitChanges: vi.fn(),
  gitFileDiff: vi.fn(),
  resolvePath: vi.fn(),
  openPath: vi.fn(),
  editorDirty: vi.fn(() => Promise.resolve()),
  editorExit: vi.fn(() => Promise.resolve()),
}));

vi.mock("../../src/editor/editorApi", () => ({
  gitStatus: vi.fn(),
  gitFileDiffSide: vi.fn(),
}));

const FAKE_PATHS = [
  "src/all-a.ts",
  "all-b.md",
  "src/staged-a.ts",
  "src/unstaged-b.ts",
  "src/both-c.ts",
  "src/new-name.ts",
  "src/c-conflict.ts",
  "fake-untracked.txt",
  ".env-fake",
];

const changed = (path: string, over: Partial<ChangedFile> = {}): ChangedFile => ({
  path,
  oldPath: null,
  status: "modified",
  additions: 2,
  deletions: 1,
  binary: false,
  ...over,
});

const answer = (files: ChangedFile[], over: Partial<ChangeList> = {}): ChangeList => ({
  repo: true,
  files,
  ignored: [],
  truncated: false,
  ...over,
});

const entry = (path: string, over: Partial<StatusEntry> = {}): StatusEntry => ({
  path,
  oldPath: null,
  staged: null,
  unstaged: null,
  untracked: false,
  ignored: false,
  conflicted: false,
  ...over,
});

const status = (entries: StatusEntry[], over: Partial<StatusList> = {}): StatusList => ({
  repo: true,
  branch: "fake-branch",
  entries,
  truncated: false,
  ...over,
});

const fileDiff = (path: string, over: Partial<FileDiff> = {}): FileDiff => ({
  path,
  status: "modified",
  binary: false,
  tooLarge: false,
  hunks: [],
  ...over,
});

const oneHunk = (path: string, lines: DiffLine[]): FileDiff =>
  fileDiff(path, {
    hunks: [
      {
        id: "0000000000000000",
        oldStart: 1,
        oldLines: 2,
        newStart: 1,
        newLines: 2,
        header: "@@ -1,2 +1,2 @@",
        lines,
      },
    ],
  });

const FOX: DiffLine[] = [
  { op: " ", text: "keep", oldNo: 1, newNo: 1 },
  { op: "-", text: "the quick fox", oldNo: 2, newNo: null },
  { op: "+", text: "the slow fox", oldNo: null, newNo: 2 },
];

function sessionStore(key = "k1") {
  const store = createChatStore();
  const event: AgentEvent = {
    kind: "assistantMessage",
    messageId: "m1",
    blocks: FAKE_PATHS.map((p, i) => ({
      type: "toolUse" as const,
      id: `t${i}`,
      name: "Edit",
      input: { file_path: `/repo/${p}`, old_string: "x", new_string: "y" },
    })),
  };
  store.dispatch(key, event, 1);
  return store;
}

function mount(key = "k1") {
  render(<ChangesView sessionKey={key} cwd="/repo" store={sessionStore(key)} />);
}

const showGroup = () =>
  screen.queryByRole("radiogroup", { name: "Show" }) ??
  screen.queryByRole("group", { name: "Show" });
const findShow = async () => {
  await waitFor(() => expect(showGroup()).not.toBeNull());
  return showGroup() as HTMLElement;
};
const ALL = /^All$/;
const STAGED = /^Staged\b/;
const UNSTAGED = /^Not staged\b/;
const radio = (name: RegExp) => within(showGroup() as HTMLElement).getByRole("radio", { name });
const choose = async (name: RegExp) => {
  await findShow();
  fireEvent.click(radio(name));
  await waitFor(() => expect(radio(name)).toBeChecked());
};

const MARK = /Added|Modified|Deleted|Renamed|Untracked|Type changed|In conflict/;
const rows = () => screen.queryAllByRole("button").filter((b) => MARK.test(b.textContent ?? ""));
const row = (path: string) => rows().find((b) => (b.textContent ?? "").includes(path));
const findRow = async (path: string) => {
  await waitFor(() => expect(row(path)).toBeDefined());
  return row(path) as HTMLElement;
};
const diffLines = () => [
  ...document.querySelectorAll(".diff-line.diff-ctx, .diff-line.diff-del, .diff-line.diff-add"),
];

beforeEach(() => {
  vi.mocked(api.gitChanges)
    .mockReset()
    .mockResolvedValue(answer([changed("src/all-a.ts"), changed("all-b.md")]));
  vi.mocked(api.gitFileDiff)
    .mockReset()
    .mockImplementation((_cwd, path) => Promise.resolve(fileDiff(path)));
  vi.mocked(api.resolvePath)
    .mockReset()
    .mockImplementation((cwd, path) => Promise.resolve(`${cwd}/${path}`));
  vi.mocked(api.openPath).mockReset().mockResolvedValue(undefined);
  vi.mocked(editorApi.gitStatus)
    .mockReset()
    .mockResolvedValue(
      status([
        entry("src/staged-a.ts", { staged: "modified" }),
        entry("src/unstaged-b.ts", { unstaged: "modified" }),
      ]),
    );
  vi.mocked(editorApi.gitFileDiffSide)
    .mockReset()
    .mockImplementation((_cwd, path) => Promise.resolve(fileDiff(path)));
});

afterEach(() => {
  cleanup();
  for (const p of ["/repo/src/staged-a.ts", "/elsewhere/fake.ts"]) setDirty(p, false);
});

test("switch_shows_all_staged_and_not_staged", async () => {
  mount();
  const group = await findShow();
  expect(within(group).getAllByRole("radio")).toHaveLength(3);
  expect(radio(ALL)).toBeInTheDocument();
  expect(radio(STAGED)).toBeInTheDocument();
  expect(radio(UNSTAGED)).toBeInTheDocument();

  await choose(ALL);
  await findRow("src/all-a.ts");
  await findRow("all-b.md");
  expect(row("src/staged-a.ts")).toBeUndefined();

  await choose(STAGED);
  await findRow("src/staged-a.ts");
  await waitFor(() => expect(row("src/all-a.ts")).toBeUndefined());
  expect(row("src/unstaged-b.ts")).toBeUndefined();

  await choose(UNSTAGED);
  await findRow("src/unstaged-b.ts");
  await waitFor(() => expect(row("src/staged-a.ts")).toBeUndefined());
  expect(row("all-b.md")).toBeUndefined();
});

test("counts_beside_each_choice", async () => {
  const counted = status([
    entry("src/staged-a.ts", { staged: "modified" }),
    entry("src/staged-z.ts", { staged: "added" }),
    entry("src/unstaged-b.ts", { unstaged: "modified" }),
    entry("src/unstaged-y.ts", { unstaged: "deleted" }),
    entry("fake-untracked.txt", { untracked: true }),
    entry("src/c-conflict.ts", { conflicted: true }),
    entry(".env-fake", { ignored: true }),
  ]);
  expect(countsOf(counted)).toEqual({ staged: 3, unstaged: 4 });

  vi.mocked(editorApi.gitStatus).mockResolvedValue(counted);
  mount();
  await findShow();
  await waitFor(() => expect(radio(STAGED)).toHaveAccessibleName("Staged 3"));
  expect(radio(UNSTAGED)).toHaveAccessibleName("Not staged 4");
  expect(radio(ALL)).toHaveAccessibleName("All");
  expect(editorApi.gitStatus).toHaveBeenCalledWith("/repo");
});

test("rows_fetch_their_side", async () => {
  vi.mocked(editorApi.gitFileDiffSide).mockImplementation((_cwd, path) =>
    Promise.resolve(oneHunk(path, FOX)),
  );
  mount();
  await choose(STAGED);
  fireEvent.click(await findRow("src/staged-a.ts"));
  await waitFor(() =>
    expect(editorApi.gitFileDiffSide).toHaveBeenCalledWith("/repo", "src/staged-a.ts", "staged"),
  );
  expect(await screen.findByText(/@@ -1,2 \+1,2 @@/)).toBeInTheDocument();
  await waitFor(() => expect(diffLines()).toHaveLength(3));
  const [ctx, del, add] = diffLines();
  expect(ctx).toHaveClass("diff-ctx");
  expect(del.textContent).toContain("- the quick fox");
  expect(add.textContent).toContain("+ the slow fox");
  expect(api.gitFileDiff).not.toHaveBeenCalledWith("/repo", "src/staged-a.ts");

  await choose(UNSTAGED);
  fireEvent.click(await findRow("src/unstaged-b.ts"));
  await waitFor(() =>
    expect(editorApi.gitFileDiffSide).toHaveBeenCalledWith(
      "/repo",
      "src/unstaged-b.ts",
      "unstaged",
    ),
  );
});

test("file_in_both_lists", async () => {
  const both = status([entry("src/both-c.ts", { staged: "modified", unstaged: "modified" })]);
  expect(rowsFor(both, "staged").map((r) => r.path)).toEqual(["src/both-c.ts"]);
  expect(rowsFor(both, "unstaged").map((r) => r.path)).toEqual(["src/both-c.ts"]);
  expect(countsOf(both)).toEqual({ staged: 1, unstaged: 1 });

  vi.mocked(editorApi.gitStatus).mockResolvedValue(both);
  mount();
  await choose(STAGED);
  fireEvent.click(await findRow("src/both-c.ts"));
  await waitFor(() =>
    expect(editorApi.gitFileDiffSide).toHaveBeenCalledWith("/repo", "src/both-c.ts", "staged"),
  );
  await choose(UNSTAGED);
  fireEvent.click(await findRow("src/both-c.ts"));
  await waitFor(() =>
    expect(editorApi.gitFileDiffSide).toHaveBeenCalledWith("/repo", "src/both-c.ts", "unstaged"),
  );
});

test("renames_show_the_old_path", async () => {
  const renamed = status([
    entry("src/new-name.ts", { oldPath: "src/old-name.ts", staged: "renamed" }),
  ]);
  expect(rowsFor(renamed, "staged")).toEqual([
    { path: "src/new-name.ts", oldPath: "src/old-name.ts", mark: "renamed" },
  ]);

  vi.mocked(editorApi.gitStatus).mockResolvedValue(renamed);
  mount();
  await choose(STAGED);
  const text = (await findRow("src/new-name.ts")).textContent ?? "";
  expect(text).toMatch(/R\s*Renamed/);
  expect(text).toContain("src/old-name.ts");
});

test("conflicts_say_so", async () => {
  const conflicted = status([entry("src/c-conflict.ts", { conflicted: true })]);
  expect(rowsFor(conflicted, "staged")).toEqual([
    { path: "src/c-conflict.ts", oldPath: null, mark: "conflicted" },
  ]);
  expect(rowsFor(conflicted, "unstaged").map((r) => r.mark)).toEqual(["conflicted"]);

  vi.mocked(editorApi.gitStatus).mockResolvedValue(conflicted);
  mount();
  await choose(UNSTAGED);
  expect((await findRow("src/c-conflict.ts")).textContent).toContain("In conflict");
  await choose(STAGED);
  const conflictRow = await findRow("src/c-conflict.ts");
  expect(conflictRow.textContent).toContain("In conflict");
  fireEvent.click(conflictRow);
  await waitFor(() => expect(api.gitFileDiff).toHaveBeenCalledWith("/repo", "src/c-conflict.ts"));
  const sideCalls = vi.mocked(editorApi.gitFileDiffSide).mock.calls;
  expect(sideCalls.filter(([, path]) => path === "src/c-conflict.ts")).toEqual([]);
});

test("ignored_entries_never_show", async () => {
  const withIgnored = status([
    entry("src/unstaged-b.ts", { unstaged: "modified" }),
    entry(".env-fake", { ignored: true }),
    entry("fake-untracked.txt", { untracked: true }),
  ]);
  expect(rowsFor(withIgnored, "unstaged")).toEqual([
    { path: "fake-untracked.txt", oldPath: null, mark: "untracked" },
    { path: "src/unstaged-b.ts", oldPath: null, mark: "modified" },
  ]);
  expect(rowsFor(withIgnored, "staged")).toEqual([]);

  vi.mocked(editorApi.gitStatus).mockResolvedValue(withIgnored);
  mount();
  await choose(UNSTAGED);
  await findRow("src/unstaged-b.ts");
  expect((await findRow("fake-untracked.txt")).textContent).toContain("Untracked");
  expect(radio(UNSTAGED)).toHaveAccessibleName("Not staged 2");
  const ignoredButtons = () =>
    screen.queryAllByRole("button").filter((b) => (b.textContent ?? "").includes(".env-fake"));
  expect(ignoredButtons()).toHaveLength(0);
  await choose(STAGED);
  expect(ignoredButtons()).toHaveLength(0);
});

test("choice_is_kept_per_window", async () => {
  mount("k1");
  await choose(UNSTAGED);
  cleanup();

  mount("k2");
  await findShow();
  expect(radio(UNSTAGED)).toBeChecked();
  expect(radio(ALL)).not.toBeChecked();
  await findRow("src/unstaged-b.ts");

  await choose(STAGED);
  cleanup();
  mount("k1");
  await findShow();
  expect(radio(STAGED)).toBeChecked();
});

test("refresh_after_a_save", async () => {
  mount();
  await choose(STAGED);
  fireEvent.click(await findRow("src/staged-a.ts"));
  await waitFor(() =>
    expect(editorApi.gitFileDiffSide).toHaveBeenCalledWith("/repo", "src/staged-a.ts", "staged"),
  );
  await act(async () => {});

  const statusCalls = () => vi.mocked(editorApi.gitStatus).mock.calls.length;
  const diffCalls = () =>
    vi
      .mocked(editorApi.gitFileDiffSide)
      .mock.calls.filter(([, path, side]) => path === "src/staged-a.ts" && side === "staged")
      .length;

  const outside = statusCalls();
  act(() => setDirty("/elsewhere/fake.ts", true));
  act(() => setDirty("/elsewhere/fake.ts", false));
  await act(async () => {});
  expect(statusCalls()).toBe(outside);

  const before = statusCalls();
  const diffsBefore = diffCalls();
  act(() => setDirty("/repo/src/staged-a.ts", true));
  await act(async () => {});
  expect(statusCalls()).toBe(before);
  act(() => setDirty("/repo/src/staged-a.ts", false));
  await waitFor(() => expect(statusCalls()).toBeGreaterThan(before));
  expect(vi.mocked(editorApi.gitStatus).mock.lastCall).toEqual(["/repo"]);
  await waitFor(() => expect(diffCalls()).toBeGreaterThan(diffsBefore));
});

test("not_a_repository_hides_the_switch", async () => {
  vi.mocked(api.gitChanges).mockResolvedValue(answer([], { repo: false }));
  vi.mocked(editorApi.gitStatus).mockResolvedValue(status([], { repo: false, branch: null }));
  mount();
  expect(await screen.findByText("Diffs need a git repository.")).toBeInTheDocument();
  await waitFor(() => expect(showGroup()).toBeNull());
  expect(screen.queryByRole("radio", { name: STAGED })).toBeNull();
  expect(screen.queryByRole("radio", { name: UNSTAGED })).toBeNull();
  expect(editorApi.gitFileDiffSide).not.toHaveBeenCalled();
});

test("all_keeps_the_old_view", async () => {
  vi.mocked(api.gitChanges).mockResolvedValue(
    answer([
      changed("src/all-a.ts"),
      changed("c2.txt", { oldPath: "c.txt", status: "renamed", additions: 0, deletions: 0 }),
    ]),
  );
  vi.mocked(api.gitFileDiff).mockImplementation((_cwd, path) =>
    Promise.resolve(oneHunk(path, FOX)),
  );
  mount();
  await choose(ALL);
  const sideCalls = () => vi.mocked(editorApi.gitFileDiffSide).mock.calls.length;
  const sideBefore = sideCalls();
  expect((await findRow("src/all-a.ts")).textContent).toMatch(
    /M\s*Modified.*src\/all-a\.ts.*\+2\s*−1/,
  );
  expect((await findRow("c2.txt")).textContent).toMatch(/R\s*Renamed.*c\.txt → c2\.txt/);
  fireEvent.click(await findRow("src/all-a.ts"));
  await waitFor(() => expect(api.gitFileDiff).toHaveBeenCalledWith("/repo", "src/all-a.ts"));
  expect(await screen.findByText(/@@ -1,2 \+1,2 @@/)).toBeInTheDocument();
  await waitFor(() => expect(diffLines()).toHaveLength(3));
  const [, del, add] = diffLines();
  const marked = (line: Element) =>
    [...line.querySelectorAll("mark[data-change]")].map((m) => m.textContent);
  expect(marked(del)).toContain("quick");
  expect(marked(add)).toContain("slow");
  expect(screen.getByRole("radio", { name: "This session's files" })).toBeInTheDocument();
  expect(sideCalls()).toBe(sideBefore);
});
