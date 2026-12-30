import { cleanup, fireEvent, screen, waitFor, within } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import type { FolderEntry, FolderList } from "../../src/api";
import * as editorApi from "../../src/editor/editorApi";
import { activity } from "../edit-routing/helpers";
import { findItem, openFolder } from "../explorer/helpers";
import { dragLabel, installPointer, pointerUp, removePointer } from "../p9-tree-drag/pointer";
import { dragTo, dropAt } from "../p9-tree-drag/scene";
import {
  FakeResizeObserver,
  openScene,
  PTY,
  pasted,
  showChat,
  showTerminal,
  visibleTerminal,
} from "../p10-terminal-drop/scene";
import { installMatchMedia, tauri } from "../theme/harness";
import { usePlatform } from "../viewer-routing/helpers";

vi.mock("@xterm/xterm", async () => (await import("../p10-terminal-drop/scene")).xtermMock());
vi.mock("@xterm/addon-fit", async () => (await import("../p10-terminal-drop/scene")).fitMock());
vi.mock("../../src/api", async () => (await import("../workspace/helpers")).createApiMock());
vi.mock("../../src/editor/editorApi");
vi.mock("../../src/viewer/ViewerSlot", async () =>
  (await import("../viewer-routing/helpers")).viewerSlotMock(),
);
vi.mock("@tauri-apps/api/webview", async () =>
  (await import("../p10-terminal-drop/scene")).webviewMock(),
);

await import("../../src/api");
const { resetScene } = await import("../p10-terminal-drop/scene");
const { releaseTerminal } = await import("../../src/TerminalTab");

vi.setConfig({ testTimeout: 20_000 });

const ROOT = "/fake/left";
const NOTES = `${ROOT}/src/my notes.md`;
const TERMINAL_AT = { x: 1500, y: 300 };

const entry = (name: string, kind: "file" | "folder"): FolderEntry => ({
  name,
  kind,
  inside: true,
  repo: false,
});

function serveDisk() {
  const levels: Record<string, FolderEntry[]> = {
    "": [entry("src", "folder")],
    src: [entry("my notes.md", "file")],
  };
  vi.mocked(editorApi.filesList).mockImplementation((_cwd: string, rel: string) => {
    const entries = levels[rel];
    if (!entries) return Promise.reject(`Fake: no listing for "${rel}"`);
    const list: FolderList = { root: ROOT, entries, total: entries.length, unreadable: 0 };
    return Promise.resolve(list);
  });
  vi.mocked(editorApi.gitStatus).mockResolvedValue({
    repo: false,
    branch: null,
    entries: [],
    truncated: false,
  });
}

beforeEach(() => {
  resetScene();
  localStorage.clear();
  tauri.setTheme.mockReset();
  tauri.setTheme.mockResolvedValue(undefined);
  installMatchMedia(false);
  usePlatform(true);
  vi.stubGlobal("ResizeObserver", FakeResizeObserver);
  serveDisk();
});

afterEach(() => {
  cleanup();
  removePointer();
  releaseTerminal(PTY);
  vi.restoreAllMocks();
  localStorage.clear();
});

// The session's terminal in its pane and the session's folder in the sidebar's tree.
async function scene() {
  const pane = await openScene("posix");
  const term = await showTerminal(pane);
  fireEvent.click(activity().getByRole("button", { name: "Files" }));
  await openFolder("src");
  const row = () => within(screen.getByRole("tree")).getAllByText("my notes.md")[0];
  await findItem("my notes.md");
  let pressed: Element = document.body;
  installPointer((x) => {
    if (x < 100) return pressed;
    if (x >= 1000) return visibleTerminal()?.element ?? pane;
    return document.body;
  });
  const press = () => {
    pressed = row();
    return pressed;
  };
  return { pane, term, press };
}

test("a_tree_drag_onto_a_terminal_inserts_end_to_end", async () => {
  const s = await scene();
  const notesTabs = () =>
    within(s.pane)
      .getAllByRole("tab")
      .filter((t) => t.textContent?.includes("my notes.md"));
  expect(notesTabs()).toHaveLength(0);

  const row = s.press();
  await dragTo(row, TERMINAL_AT);
  expect(dragLabel("my notes.md")?.textContent ?? "").toContain("Insert path");
  pointerUp(row, TERMINAL_AT);
  await waitFor(() => expect(s.term.paste).toHaveBeenCalledWith(`'${NOTES}' `));
  expect(s.term.paste).toHaveBeenCalledTimes(1);
  expect(s.term.focus).toHaveBeenCalled();
  expect(dragLabel("my notes.md")).toBeNull();
  expect(notesTabs(), "the pane under it opens nothing").toHaveLength(0);

  // With the chat shown, the terminal takes no drag and the pane opens the file instead.
  await showChat(s.pane);
  await dropAt(s.press(), TERMINAL_AT);
  expect(pasted()).toEqual([`'${NOTES}' `]);
  await waitFor(() => expect(notesTabs()).toHaveLength(1));
});
