import { act, cleanup, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import type { AgentEvent } from "../../src/agent-types";
import type { ChangedFile, ChangeList, DiffLine, FileDiff } from "../../src/api";
import * as api from "../../src/api";
import ChangesView from "../../src/changes/ChangesView";
import { createChatStore } from "../../src/chat/sessionStore";

vi.mock("../../src/api", () => ({
  gitChanges: vi.fn(),
  gitFileDiff: vi.fn(),
  resolvePath: vi.fn(),
  openPath: vi.fn(),
}));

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

const fileDiff = (path: string, over: Partial<FileDiff> = {}): FileDiff => ({
  path,
  status: "modified",
  binary: false,
  tooLarge: false,
  hunks: [],
  ...over,
});

const oneHunk = (lines: DiffLine[]): FileDiff =>
  fileDiff("src/a.ts", {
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

function sessionStore(paths: string[] = ["/repo/src/a.ts", "/repo/b.md"]) {
  const store = createChatStore();
  if (paths.length > 0) {
    const event: AgentEvent = {
      kind: "assistantMessage",
      messageId: "m1",
      blocks: [
        ...paths.map((p, i) => ({
          type: "toolUse" as const,
          id: `t${i}`,
          name: "Edit",
          input: { file_path: p, old_string: "x", new_string: "y" },
        })),
        {
          type: "toolUse" as const,
          id: "t-read",
          name: "Read",
          input: { file_path: "/repo/c.ts" },
        },
      ],
    };
    store.dispatch("k1", event, 1);
  }
  return store;
}

function mount(store = sessionStore()) {
  render(<ChangesView sessionKey="k1" cwd="/repo" store={store} />);
  return store;
}

const STATUS = /Added|Modified|Deleted|Renamed|Untracked|Type changed/;
const rows = () => screen.queryAllByRole("button").filter((b) => STATUS.test(b.textContent ?? ""));
const row = (path: string) => rows().find((b) => (b.textContent ?? "").includes(path));
const findRow = async (path: string) => {
  await waitFor(() => expect(row(path)).toBeDefined());
  return row(path) as HTMLElement;
};
const diffLines = () => [
  ...document.querySelectorAll(".diff-line.diff-ctx, .diff-line.diff-del, .diff-line.diff-add"),
];
const gutters = (line: Element) =>
  [...line.querySelectorAll(".diff-gutter")]
    .map((g) => (g.textContent ?? "").trim())
    .filter(Boolean);

beforeEach(() => {
  vi.mocked(api.gitChanges)
    .mockReset()
    .mockResolvedValue(answer([changed("src/a.ts"), changed("b.md")]));
  vi.mocked(api.gitFileDiff)
    .mockReset()
    .mockImplementation((_cwd, path) => Promise.resolve(fileDiff(path)));
  vi.mocked(api.resolvePath)
    .mockReset()
    .mockImplementation((cwd, path) => Promise.resolve(`${cwd}/${path}`));
  vi.mocked(api.openPath).mockReset().mockResolvedValue(undefined);
});

afterEach(cleanup);

test("session_scope_asks_for_touched_files", async () => {
  mount();
  await waitFor(() => expect(api.gitChanges).toHaveBeenCalled());
  const [cwd, paths] = vi.mocked(api.gitChanges).mock.calls[0];
  expect(cwd).toBe("/repo");
  expect([...(paths ?? [])].sort()).toEqual(["b.md", "src/a.ts"]);
  expect(screen.getByRole("radio", { name: "This session's files" })).toBeChecked();
});

test("folder_scope_asks_for_everything", async () => {
  mount();
  await waitFor(() => expect(api.gitChanges).toHaveBeenCalledTimes(1));
  fireEvent.click(screen.getByRole("radio", { name: "All changes in this folder" }));
  await waitFor(() => expect(api.gitChanges).toHaveBeenLastCalledWith("/repo", null));
});

test("rows_show_status_path_and_counts", async () => {
  vi.mocked(api.gitChanges).mockResolvedValue(
    answer([
      changed("src/a.ts"),
      changed("c2.txt", { oldPath: "c.txt", status: "renamed", additions: 0, deletions: 0 }),
      changed("bin/logo.png", { additions: null, deletions: null, binary: true }),
    ]),
  );
  mount();
  expect((await findRow("src/a.ts")).textContent).toMatch(/M\s*Modified.*src\/a\.ts.*\+2\s*−1/);
  expect((await findRow("c2.txt")).textContent).toMatch(/R\s*Renamed.*c\.txt → c2\.txt/);
  const binary = await findRow("bin/logo.png");
  expect(binary.textContent).toContain("Binary");
  expect(binary.textContent).not.toMatch(/\+\d/);
});

test("first_file_is_shown", async () => {
  mount();
  await waitFor(() => expect(api.gitFileDiff).toHaveBeenCalledWith("/repo", "src/a.ts"));
  await waitFor(() => expect(row("src/a.ts")).toHaveAttribute("aria-current", "true"));
  expect(row("b.md")).not.toHaveAttribute("aria-current", "true");
});

test("hunks_render_with_numbers_and_marks", async () => {
  vi.mocked(api.gitFileDiff).mockResolvedValue(
    oneHunk([
      { op: " ", text: "keep", oldNo: 1, newNo: 1 },
      { op: "-", text: "the quick fox", oldNo: 2, newNo: null },
      { op: "+", text: "the slow fox", oldNo: null, newNo: 2 },
    ]),
  );
  mount();
  expect(await screen.findByText(/@@ -1,2 \+1,2 @@/)).toBeInTheDocument();
  await waitFor(() => expect(diffLines()).toHaveLength(3));
  const [ctx, del, add] = diffLines();
  expect(ctx).toHaveClass("diff-ctx");
  expect(del).toHaveClass("diff-del");
  expect(add).toHaveClass("diff-add");
  expect(gutters(ctx)).toEqual(["1", "1"]);
  expect(gutters(del)).toEqual(["2"]);
  expect(gutters(add)).toEqual(["2"]);
  expect(ctx.textContent).toContain("  keep");
  expect(del.textContent).toContain("- the quick fox");
  expect(add.textContent).toContain("+ the slow fox");
  const marked = (line: Element) =>
    [...line.querySelectorAll("mark[data-change]")].map((m) => m.textContent);
  expect(marked(del)).toContain("quick");
  expect(marked(add)).toContain("slow");
  expect(marked(ctx)).toEqual([]);
});

test("binary_and_large", async () => {
  vi.mocked(api.gitFileDiff).mockResolvedValue(fileDiff("src/a.ts", { binary: true }));
  mount();
  expect(await screen.findByText("Binary file")).toBeInTheDocument();
  cleanup();

  vi.mocked(api.gitFileDiff).mockResolvedValue(fileDiff("src/a.ts", { tooLarge: true }));
  mount();
  expect(await screen.findByText("Too large to show")).toBeInTheDocument();
});

test("ignored_and_unchanged", async () => {
  vi.mocked(api.gitChanges).mockResolvedValue(answer([changed("src/a.ts")], { ignored: [".env"] }));
  mount();
  expect(await screen.findByText("Not shown: ignored by git")).toBeInTheDocument();
  expect(screen.getByText(".env")).toBeInTheDocument();
  expect(
    screen.queryAllByRole("button").filter((b) => (b.textContent ?? "").includes(".env")),
  ).toHaveLength(0);
  expect(
    screen.getByText("1 touched file has no changes against the last commit."),
  ).toBeInTheDocument();
});

test("not_a_repository", async () => {
  vi.mocked(api.gitChanges).mockResolvedValue(answer([], { repo: false }));
  mount();
  expect(await screen.findByText("Diffs need a git repository.")).toBeInTheDocument();
  expect(document.body.textContent).toContain("src/a.ts");
  expect(document.body.textContent).toContain("b.md");
  const pathButtons = screen
    .queryAllByRole("button")
    .filter((b) => /src\/a\.ts|b\.md/.test(b.textContent ?? ""));
  expect(pathButtons).toHaveLength(0);
  expect(api.gitFileDiff).not.toHaveBeenCalled();
});

test("no_touched_files", async () => {
  mount(sessionStore([]));
  expect(
    await screen.findByText("This session has not changed any files yet."),
  ).toBeInTheDocument();
  expect(api.gitChanges).not.toHaveBeenCalled();
  expect(api.gitFileDiff).not.toHaveBeenCalled();
});

test("refresh_after_a_turn", async () => {
  const store = mount();
  await waitFor(() => expect(row("src/a.ts")).toHaveAttribute("aria-current", "true"));
  fireEvent.click(await findRow("b.md"));
  await waitFor(() => expect(row("b.md")).toHaveAttribute("aria-current", "true"));
  const before = vi.mocked(api.gitChanges).mock.calls.length;

  act(() => {
    store.dispatch("k1", { kind: "turnEnd", isError: false, durationMs: 5 }, 2);
  });
  await waitFor(() => expect(vi.mocked(api.gitChanges).mock.calls.length).toBeGreaterThan(before));
  await waitFor(() => expect(row("b.md")).toHaveAttribute("aria-current", "true"));
  expect(row("src/a.ts")).not.toHaveAttribute("aria-current", "true");
});

test("open_uses_the_system_app", async () => {
  mount();
  fireEvent.click(await screen.findByRole("button", { name: /^Open\b/ }));
  await waitFor(() => expect(api.openPath).toHaveBeenCalledWith("/repo/src/a.ts"));
  expect(api.resolvePath).toHaveBeenCalledWith("/repo", "src/a.ts");
  const resolved = vi.mocked(api.resolvePath).mock.invocationCallOrder[0];
  const opened = vi.mocked(api.openPath).mock.invocationCallOrder[0];
  expect(resolved).toBeLessThan(opened);
});

test("errors_are_shown", async () => {
  vi.mocked(api.gitChanges).mockRejectedValue("Git took too long");
  mount();
  expect(await screen.findByText("Git took too long")).toBeInTheDocument();
  const before = vi.mocked(api.gitChanges).mock.calls.length;
  fireEvent.click(screen.getByRole("button", { name: "Refresh" }));
  await waitFor(() => expect(vi.mocked(api.gitChanges).mock.calls.length).toBeGreaterThan(before));
});

test("diff_text_is_inert", async () => {
  vi.mocked(api.gitFileDiff).mockResolvedValue(
    oneHunk([{ op: "+", text: "<img src=x>\u202Eend", oldNo: null, newNo: 1 }]),
  );
  mount();
  await waitFor(() => expect(diffLines()).toHaveLength(1));
  const [line] = diffLines();
  expect(document.querySelector("img")).toBeNull();
  expect(line.textContent).toContain("<img src=x>");
  expect(line.textContent).not.toContain("\u202E");
  const marks = [...line.querySelectorAll(".text-control")].map((m) => m.textContent);
  expect(marks).toEqual(["<U+202E>"]);
});
