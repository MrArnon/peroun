import { cleanup, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import type { ChangeList, FileDiff } from "../../src/api";
import * as api from "../../src/api";
import ChangesView from "../../src/changes/ChangesView";
import { createChatStore } from "../../src/chat/sessionStore";

vi.mock("../../src/api", () => ({
  gitChanges: vi.fn(),
  gitFileDiff: vi.fn(),
  resolvePath: vi.fn(),
  openPath: vi.fn(),
}));

const file = (path: string) => ({
  path,
  oldPath: null,
  status: "modified" as const,
  additions: 1,
  deletions: 0,
  binary: false,
});
const list = (paths: string[]): ChangeList => ({
  repo: true,
  files: paths.map(file),
  ignored: [],
  truncated: false,
});
const diff = (path: string): FileDiff => ({
  path,
  status: "modified",
  binary: false,
  tooLarge: false,
  hunks: [],
});

const store = createChatStore();
store.dispatch(
  "k-visible",
  {
    kind: "assistantMessage",
    messageId: "m1",
    blocks: [
      {
        type: "toolUse",
        id: "t1",
        name: "Edit",
        input: { file_path: "/repo/fake-a.ts", old_string: "x", new_string: "y" },
      },
    ],
  },
  1,
);
const view = (visible: boolean) => (
  <ChangesView sessionKey="k-visible" cwd="/repo" store={store} visible={visible} />
);

beforeEach(() => {
  vi.mocked(api.gitChanges)
    .mockReset()
    .mockResolvedValue(list(["fake-a.ts"]));
  vi.mocked(api.gitFileDiff)
    .mockReset()
    .mockImplementation((_cwd, path) => Promise.resolve(diff(path)));
});

afterEach(cleanup);

test("becoming_visible_refreshes_the_list", async () => {
  const { rerender } = render(view(true));
  await waitFor(() => expect(api.gitChanges).toHaveBeenCalledTimes(1));

  rerender(view(false));
  vi.mocked(api.gitChanges).mockResolvedValue(list(["fake-b.ts"]));
  rerender(view(true));

  await waitFor(() => expect(api.gitChanges).toHaveBeenCalledTimes(2));
  expect((await screen.findAllByText("fake-b.ts")).length).toBeGreaterThan(0);
});

test("a_diff_that_loads_clears_an_earlier_diff_failure", async () => {
  vi.mocked(api.gitChanges).mockResolvedValue(list(["fake-a.ts", "fake-c.ts"]));
  vi.mocked(api.gitFileDiff).mockImplementation((_cwd, path) =>
    path === "fake-a.ts"
      ? Promise.reject(new Error("fake diff failure"))
      : Promise.resolve(diff(path)),
  );
  render(view(true));
  expect((await screen.findByRole("alert")).textContent).toContain("fake diff failure");

  const rows = await screen.findAllByText("fake-c.ts");
  fireEvent.click(rows[0]);
  await waitFor(() => expect(api.gitFileDiff).toHaveBeenCalledWith("/repo", "fake-c.ts"));
  await waitFor(() => expect(screen.queryByRole("alert")).toBeNull());
});
