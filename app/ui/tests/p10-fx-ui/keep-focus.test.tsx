import { act, cleanup, fireEvent, screen, waitFor } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import * as scm from "../../src/changes/scmApi";
import {
  changes,
  choose,
  DONE,
  entry,
  findShowButton,
  menuItems,
  mount,
  resetMocks,
  STAGED,
  settle,
  showButton,
  state,
  status,
  UNSTAGED,
} from "../p10-stage/helpers";

vi.mock("../../src/api", async (importOriginal) => ({
  ...(await importOriginal<typeof import("../../src/api")>()),
  gitChanges: vi.fn(),
  gitFileDiff: vi.fn(),
  resolvePath: vi.fn(),
  openPath: vi.fn(),
  editorDirty: vi.fn(() => Promise.resolve()),
  editorExit: vi.fn(() => Promise.resolve()),
}));

vi.mock("../../src/editor/editorApi", async (importOriginal) => ({
  ...(await importOriginal<typeof import("../../src/editor/editorApi")>()),
  gitStatus: vi.fn(),
  gitFileDiffSide: vi.fn(),
}));

vi.mock("../../src/changes/scmApi", async (importOriginal) => ({
  ...(await importOriginal<typeof import("../../src/changes/scmApi")>()),
  gitStage: vi.fn(),
  gitUnstage: vi.fn(),
  gitDiscard: vi.fn(),
  gitStageHunk: vi.fn(),
  gitUnstageHunk: vi.fn(),
  gitDiscardHunk: vi.fn(),
}));

const NAMES = ["fake-alpha.ts", "fake-beta.ts", "fake-gamma.ts"];

beforeEach(() => {
  resetMocks();
  state.changes = changes([]);
  state.status = status(NAMES.map((p) => entry(p, { unstaged: "modified" })));
  const move = (_cwd: string, paths: string[], to: "staged" | "unstaged") => {
    state.status = status(
      state.status.entries.map((e) =>
        paths.includes(e.path)
          ? entry(e.path, to === "staged" ? { staged: "modified" } : { unstaged: "modified" })
          : e,
      ),
    );
    return Promise.resolve(DONE);
  };
  vi.mocked(scm.gitStage).mockImplementation((cwd, paths) => move(cwd, paths, "staged"));
  vi.mocked(scm.gitUnstage).mockImplementation((cwd, paths) => move(cwd, paths, "unstaged"));
});

afterEach(() => cleanup());

async function press(path: string, key: string) {
  const row = await findShowButton(path);
  act(() => row.focus());
  fireEvent.keyDown(row, { key });
  await settle();
}

const focusedPath = () => (document.activeElement as HTMLElement | null)?.dataset.path;

test("a_keyboard_stage_keeps_focus_in_the_list", async () => {
  mount();
  await choose(UNSTAGED);
  await press("fake-alpha.ts", "s");
  await waitFor(() => expect(showButton("fake-alpha.ts")).toBeUndefined());
  await waitFor(() => expect(focusedPath()).toBe("fake-beta.ts"));

  await press("fake-gamma.ts", "s");
  await waitFor(() => expect(focusedPath()).toBe("fake-beta.ts"));

  await press("fake-beta.ts", "s");
  await waitFor(() =>
    expect(document.activeElement).toBe(screen.getByRole("button", { name: "Stage all" })),
  );
});

test("a_keyboard_unstage_keeps_focus_in_the_list", async () => {
  state.status = status(NAMES.map((p) => entry(p, { staged: "modified" })));
  mount();
  await choose(STAGED);
  await press("fake-beta.ts", "u");
  await waitFor(() => expect(showButton("fake-beta.ts")).toBeUndefined());
  await waitFor(() => expect(focusedPath()).toBe("fake-gamma.ts"));
});

test("a_stage_from_the_menu_keeps_focus_in_the_list", async () => {
  mount();
  await choose(UNSTAGED);
  const row = (await findShowButton("fake-alpha.ts")).closest("li") as HTMLElement;
  const items = await menuItems(row);
  const stage = items.find((i) => /^Stage/.test(i.textContent ?? "")) as HTMLElement;
  fireEvent.click(stage);
  await settle();
  await waitFor(() => expect(showButton("fake-alpha.ts")).toBeUndefined());
  await waitFor(() => expect(focusedPath()).toBe("fake-beta.ts"));
});
