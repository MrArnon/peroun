import { cleanup, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import App from "../../src/App";
import { groupItems } from "../../src/chat/group";
import type { ChatItem } from "../../src/chat/reducer";
import { installMatchMedia, tauri } from "../theme/harness";
import { mocks, resetApi } from "../workspace/helpers";

vi.mock("@xterm/xterm", async () => (await import("../workspace/helpers")).xtermMock());
vi.mock("@xterm/addon-fit", async () => (await import("../workspace/helpers")).fitMock());
vi.mock("../../src/api", async () => (await import("../workspace/helpers")).createApiMock());

beforeEach(() => {
  resetApi();
  localStorage.clear();
  tauri.setTheme.mockReset();
  tauri.setTheme.mockResolvedValue(undefined);
  installMatchMedia(false);
});

afterEach(cleanup);

const read = (id: string): ChatItem => ({
  kind: "tool",
  toolUseId: id,
  name: "Read",
  input: { file_path: `/tmp/${id}.txt` },
  result: null,
});

const assistant = (id: string, text = "", streaming = false): ChatItem => ({
  kind: "assistant",
  messageId: id,
  text,
  thinking: "",
  streaming,
});

test("empty_assistant_items_do_not_split_reads", () => {
  const rows = groupItems([assistant("m1"), read("a"), assistant("m2"), read("b")]);
  expect(rows.map((r) => r.kind)).toEqual(["readGroup"]);
  const group = rows[0];
  if (group?.kind !== "readGroup") throw new Error("expected readGroup");
  expect(group.items.map((i) => i.toolUseId)).toEqual(["a", "b"]);
});

test("assistant_items_with_content_still_split_reads", () => {
  const texted = groupItems([read("a"), assistant("m1", "looking further"), read("b")]);
  expect(texted.map((r) => r.kind)).toEqual(["item", "item", "item"]);
  const streaming = groupItems([read("a"), assistant("m1", "", true), read("b")]);
  expect(streaming.map((r) => r.kind)).toEqual(["item", "item", "item"]);
});

const headerBranch = async (branch: string) => {
  await waitFor(() => {
    const inHeader = screen
      .getAllByText(branch)
      .filter((el) => el.closest(".chat-header") !== null);
    expect(inHeader).toHaveLength(1);
  });
};

test("header_shows_branch_of_new_worktree_session", async () => {
  mocks.knownRepos.mockResolvedValue(["/work/a"]);
  mocks.worktreeCreate.mockResolvedValue({ path: "/work/a-wt", branch: "feature/x" });
  render(<App />);
  fireEvent.click(await screen.findByRole("button", { name: "New session" }));
  const dialog = await screen.findByRole("dialog", { name: "New session" });
  await within(dialog).findByRole("option", { name: "/work/a" });
  fireEvent.click(within(dialog).getByRole("checkbox", { name: "Use a worktree" }));
  fireEvent.change(within(dialog).getByRole("textbox", { name: "Description" }), {
    target: { value: "fix it" },
  });
  fireEvent.click(within(dialog).getByRole("button", { name: "Start" }));
  await waitFor(() => expect(mocks.agentStart).toHaveBeenCalled());
  await headerBranch("feature/x");
});

test("header_shows_branch_when_continuing_an_indexed_session", async () => {
  mocks.listSessions.mockResolvedValue([
    {
      id: "past-1",
      parentId: null,
      title: "Past work",
      cwd: "/work/alpha",
      gitBranch: "topic/y",
      updatedMs: 100,
      userMessages: 1,
      childCount: 0,
    },
  ]);
  render(<App />);
  fireEvent.click(await screen.findByRole("option", { name: /Past work/ }));
  fireEvent.click(await screen.findByRole("button", { name: "Continue in chat" }));
  await waitFor(() =>
    expect(mocks.agentStart).toHaveBeenCalledWith(
      expect.objectContaining({ cwd: "/work/alpha", resumeId: "past-1" }),
    ),
  );
  await headerBranch("topic/y");
});
