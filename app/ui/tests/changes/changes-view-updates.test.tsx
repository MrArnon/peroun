import { act, cleanup, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import type { AgentEvent } from "../../src/agent-types";
import type { ChangedFile, ChangeList, FileDiff } from "../../src/api";
import * as api from "../../src/api";
import ChangesView from "../../src/changes/ChangesView";
import { createChatStore } from "../../src/chat/sessionStore";
import * as words from "../../src/chat/wordDiff";

vi.mock("../../src/api", () => ({
  gitChanges: vi.fn(),
  gitFileDiff: vi.fn(),
  resolvePath: vi.fn(),
  openPath: vi.fn(),
}));

vi.mock("../../src/chat/wordDiff", async (original) => {
  const actual = await original<typeof import("../../src/chat/wordDiff")>();
  return { ...actual, wordDiff: vi.fn(actual.wordDiff) };
});

const changed = (path: string): ChangedFile => ({
  path,
  oldPath: null,
  status: "modified",
  additions: 1,
  deletions: 1,
  binary: false,
});

const answer = (files: ChangedFile[]): ChangeList => ({
  repo: true,
  files,
  ignored: [],
  truncated: false,
});

const fakeDiff: FileDiff = {
  path: "src/a.ts",
  status: "modified",
  binary: false,
  tooLarge: false,
  hunks: [
    {
      id: "0000000000000000",
      oldStart: 1,
      oldLines: 1,
      newStart: 1,
      newLines: 1,
      header: "@@ -1 +1 @@",
      lines: [
        { op: "-", text: "the quick fox", oldNo: 1, newNo: null },
        { op: "+", text: "the slow fox", oldNo: null, newNo: 1 },
      ],
    },
  ],
};

function mount() {
  const store = createChatStore();
  const event: AgentEvent = {
    kind: "assistantMessage",
    messageId: "m1",
    blocks: [
      {
        type: "toolUse",
        id: "t1",
        name: "Edit",
        input: { file_path: "/repo/src/a.ts", old_string: "x", new_string: "y" },
      },
    ],
  };
  store.dispatch("k1", event, 1);
  render(<ChangesView sessionKey="k1" cwd="/repo" store={store} />);
  return store;
}

beforeEach(() => {
  vi.mocked(api.gitChanges)
    .mockReset()
    .mockResolvedValue(answer([changed("src/a.ts")]));
  vi.mocked(api.gitFileDiff).mockReset().mockResolvedValue(fakeDiff);
  vi.mocked(api.resolvePath)
    .mockReset()
    .mockImplementation((cwd, path) => Promise.resolve(`${cwd}/${path}`));
  vi.mocked(api.openPath).mockReset().mockResolvedValue(undefined);
  vi.mocked(words.wordDiff).mockClear();
});

afterEach(cleanup);

test("streaming_does_not_redo_the_diff_or_ask_git", async () => {
  const store = mount();
  await waitFor(() => expect(document.querySelector("mark")).not.toBeNull());
  const asked = vi.mocked(api.gitChanges).mock.calls.length;
  const diffed = vi.mocked(words.wordDiff).mock.calls.length;

  act(() => {
    store.dispatch("k1", { kind: "userPrompt", text: "go on" }, 2);
    for (let i = 0; i < 5; i++)
      store.dispatch("k1", { kind: "textDelta", messageId: "m2", text: `w${i} ` }, 3 + i);
  });
  await act(async () => {});

  expect(vi.mocked(api.gitChanges).mock.calls.length).toBe(asked);
  expect(vi.mocked(words.wordDiff).mock.calls.length).toBe(diffed);
});

test("diff_takes_keyboard_focus", async () => {
  mount();
  const figure = await screen.findByRole("figure", { name: "Diff" });
  expect(figure).toHaveAttribute("tabindex", "0");
});

test("a_successful_open_clears_an_earlier_error", async () => {
  vi.mocked(api.resolvePath).mockResolvedValueOnce(null);
  mount();
  const open = await screen.findByRole("button", { name: "Open" });
  fireEvent.click(open);
  expect(await screen.findByRole("alert")).toHaveTextContent("not in this folder");
  fireEvent.click(open);
  await waitFor(() => expect(api.openPath).toHaveBeenCalledWith("/repo/src/a.ts"));
  await waitFor(() => expect(screen.queryByRole("alert")).toBeNull());
});

test("folder_scope_without_changes_says_so", async () => {
  mount();
  await waitFor(() => expect(api.gitChanges).toHaveBeenCalledTimes(1));
  vi.mocked(api.gitChanges).mockResolvedValue(answer([]));
  fireEvent.click(screen.getByRole("radio", { name: "All changes in this folder" }));
  expect(await screen.findByText("No changes against the last commit.")).toBeInTheDocument();
});
