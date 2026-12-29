import { cleanup, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import type { AgentEvent } from "../../src/agent-types";
import type { FileDiff, StatusEntry, StatusList } from "../../src/api";
import * as api from "../../src/api";
import ChangesView from "../../src/changes/ChangesView";
import { createChatStore } from "../../src/chat/sessionStore";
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

const status = (entries: StatusEntry[]): StatusList => ({
  repo: true,
  branch: "fake-branch",
  entries,
  truncated: false,
});

const fileDiff = (path: string, over: Partial<FileDiff> = {}): FileDiff => ({
  path,
  status: "modified",
  binary: false,
  tooLarge: false,
  hunks: [],
  ...over,
});

const withHunk = (path: string): FileDiff =>
  fileDiff(path, {
    hunks: [
      {
        id: "0000000000000000",
        oldStart: 1,
        oldLines: 1,
        newStart: 1,
        newLines: 1,
        header: "@@ -1 +1 @@",
        lines: [
          { op: "-", text: "fake old", oldNo: 1, newNo: null },
          { op: "+", text: "fake new", oldNo: null, newNo: 1 },
        ],
      },
    ],
  });

function mount() {
  const store = createChatStore();
  const event: AgentEvent = {
    kind: "assistantMessage",
    messageId: "m1",
    blocks: ["src/fake-a.ts", "src/fake-b.ts"].map((p, i) => ({
      type: "toolUse" as const,
      id: `t${i}`,
      name: "Edit",
      input: { file_path: `/repo/${p}`, old_string: "x", new_string: "y" },
    })),
  };
  store.dispatch("k1", event, 1);
  render(<ChangesView sessionKey="k1" cwd="/repo" store={store} />);
}

const group = () => screen.getByRole("radiogroup", { name: "Show" });
const choose = async (name: RegExp) => {
  await waitFor(() => group());
  fireEvent.click(within(group()).getByRole("radio", { name }));
};
const rowFor = (path: string) =>
  screen.queryAllByRole("button").find((b) => (b.textContent ?? "").includes(path));
const diffLines = () => document.querySelectorAll(".diff-line.diff-del, .diff-line.diff-add");

beforeEach(() => {
  vi.mocked(api.gitChanges)
    .mockReset()
    .mockResolvedValue({
      repo: true,
      files: [
        {
          path: "src/fake-a.ts",
          oldPath: null,
          status: "modified",
          additions: 1,
          deletions: 1,
          binary: false,
        },
      ],
      ignored: [],
      truncated: false,
    });
  vi.mocked(api.gitFileDiff)
    .mockReset()
    .mockImplementation((_c, path) => Promise.resolve(fileDiff(path)));
  vi.mocked(api.resolvePath)
    .mockReset()
    .mockImplementation((cwd, path) => Promise.resolve(`${cwd}/${path}`));
  vi.mocked(editorApi.gitStatus)
    .mockReset()
    .mockResolvedValue(status([entry("src/fake-b.ts", { staged: "modified" })]));
  vi.mocked(editorApi.gitFileDiffSide)
    .mockReset()
    .mockImplementation((_c, path) => Promise.resolve(withHunk(path)));
});

afterEach(cleanup);

test("a_failed_status_read_falls_back_to_all", async () => {
  mount();
  await choose(/^Staged\b/);
  await waitFor(() => expect(rowFor("src/fake-b.ts")).toBeDefined());
  cleanup();

  vi.mocked(editorApi.gitStatus).mockRejectedValue(new Error("fake time-out"));
  mount();
  await waitFor(() => expect(rowFor("src/fake-a.ts")).toBeDefined());
  expect(screen.queryByRole("alert")).toBeNull();

  vi.mocked(editorApi.gitStatus).mockResolvedValue(
    status([entry("src/fake-b.ts", { staged: "modified" })]),
  );
  fireEvent.click(screen.getByRole("button", { name: "Refresh" }));
  await waitFor(() =>
    expect(within(group()).getByRole("radio", { name: /^Staged/ })).toBeChecked(),
  );
  await choose(/^All$/);
});

test("switching_sides_drops_the_old_diff", async () => {
  vi.mocked(editorApi.gitStatus).mockResolvedValue(
    status([entry("src/fake-a.ts", { staged: "modified" })]),
  );
  mount();
  await choose(/^All$/);
  await waitFor(() => expect(rowFor("src/fake-a.ts")).toBeDefined());
  await choose(/^Staged\b/);
  await waitFor(() => expect(diffLines().length).toBe(2));

  vi.mocked(api.gitChanges).mockReturnValue(new Promise(() => {}));
  await choose(/^All$/);
  await waitFor(() => expect(diffLines().length).toBe(0));
});

test("counts_drop_while_the_status_fails", async () => {
  mount();
  await choose(/^All$/);
  await waitFor(() => within(group()).getByRole("radio", { name: "Staged 1" }));

  vi.mocked(editorApi.gitStatus).mockRejectedValue(new Error("fake time-out"));
  fireEvent.click(screen.getByRole("button", { name: "Refresh" }));
  await waitFor(() => within(group()).getByRole("radio", { name: "Staged" }));
});

test("a_staged_deletion_still_in_the_work_tree_can_be_opened", async () => {
  vi.mocked(editorApi.gitStatus).mockResolvedValue(
    status([
      entry("src/fake-kept.ts", { staged: "deleted" }),
      entry("src/fake-kept.ts", { untracked: true }),
      entry("src/fake-gone.ts", { staged: "deleted" }),
      entry("src/fake-lost.ts", { unstaged: "deleted" }),
    ]),
  );
  mount();
  await choose(/^Staged\b/);
  await waitFor(() => expect(rowFor("src/fake-kept.ts")).toBeDefined());
  fireEvent.click(rowFor("src/fake-kept.ts") as HTMLElement);
  await waitFor(() => expect(screen.getByRole("button", { name: "Open" })).toBeInTheDocument());

  fireEvent.click(rowFor("src/fake-gone.ts") as HTMLElement);
  await waitFor(() => expect(screen.queryByRole("button", { name: "Open" })).toBeNull());

  await choose(/^Not staged\b/);
  await waitFor(() => expect(rowFor("src/fake-lost.ts")).toBeDefined());
  fireEvent.click(rowFor("src/fake-lost.ts") as HTMLElement);
  await waitFor(() => expect(screen.queryByRole("button", { name: "Open" })).toBeNull());
});
