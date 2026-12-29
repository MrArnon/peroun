import { act, cleanup, fireEvent, screen, waitFor } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import * as dirty from "../../src/editor/dirty";
import { actionFor } from "../../src/keyboard";
import { forgetEditors } from "../edit-routing/editors";
import { menu, press, resetEditorApi, resetSeen, seen, showFiles } from "../edit-routing/helpers";
import { installMatchMedia, tauri } from "../theme/harness";
import {
  resetViewerApi,
  seed,
  settle,
  slots,
  tabTexts,
  usePlatform,
} from "../viewer-routing/helpers";
import { resetApi } from "../workspace/helpers";
import { editors, resetEditors } from "./fake-editor";
import { read } from "./source";

vi.mock("@xterm/xterm", async () => (await import("../workspace/helpers")).xtermMock());
vi.mock("@xterm/addon-fit", async () => (await import("../workspace/helpers")).fitMock());
vi.mock("../../src/api", async () => (await import("../edit-routing/helpers")).createEditApiMock());
vi.mock("@tauri-apps/api/event", async (importOriginal) => ({
  ...(await importOriginal<object>()),
  ...(await import("../edit-routing/helpers")).eventMock(),
}));
vi.mock("../../src/viewer/ViewerSlot", async () =>
  (await import("./fake-editor")).viewerSlotMock(),
);
vi.mock("../../src/explorer/ExplorerSlot", async () =>
  (await import("../edit-routing/helpers")).explorerSlotMock(),
);
vi.mock("../../src/search/SearchSlot", async () =>
  (await import("../edit-routing/helpers")).searchSlotMock(),
);
vi.mock("../../src/quickopen/QuickOpenSlot", async () =>
  (await import("../edit-routing/helpers")).quickOpenSlotMock(),
);

await import("../../src/api");

vi.setConfig({ testTimeout: 20_000 });

const BETA = "/r/src/beta.ts";
const GAMMA = "/r/src/gamma.ts";
const ALPHA = "/r/src/alpha.ts";
const UNSAVED = "fake unsaved text\n";

beforeEach(() => {
  resetApi();
  resetViewerApi();
  resetEditorApi();
  resetSeen();
  resetEditors();
  forgetEditors();
  localStorage.clear();
  tauri.setTheme.mockReset();
  tauri.setTheme.mockResolvedValue(undefined);
  installMatchMedia(false);
  usePlatform(true);
});

afterEach(() => {
  cleanup();
  vi.restoreAllMocks();
  localStorage.clear();
  forgetEditors();
  for (const path of [BETA, GAMMA, ALPHA, "/r/src/beta-copy.ts"]) dirty.drop(path);
});

const openFromTree = async (path: string, edit: boolean) => {
  await showFiles();
  await act(async () => {
    seen.explorer?.openFile(path, { edit });
  });
  await waitFor(() => expect(slots(path).length).toBeGreaterThan(0));
};

const editorBox = (path: string) =>
  screen.findByRole("textbox", { name: `Fake editor for ${path}` });

const withEdit = async () => {
  const [pane] = await seed([{ tabs: ["chat:k1"], active: "chat:k1" }], 0, [["k1", "/r"]]);
  await openFromTree(BETA, true);
  const box = await editorBox(BETA);
  fireEvent.change(box, { target: { value: UNSAVED } });
  await waitFor(() => expect(dirty.isDirty(BETA)).toBe(true));
  return pane as HTMLElement;
};

test("a_mounted_editor_keeps_unsaved_text_across_a_retarget", async () => {
  const pane = await withEdit();
  const first = editors.handles.get(BETA);
  expect(seen.explorer?.onRetarget, "the explorer slot gets onRetarget").toBeTypeOf("function");
  await act(async () => {
    seen.explorer?.onRetarget(BETA, GAMMA);
  });

  const box = await editorBox(GAMMA);
  expect(box).toHaveValue(UNSAVED);
  expect(slots(BETA)).toHaveLength(0);
  expect(dirty.isDirty(GAMMA)).toBe(true);
  expect(dirty.isDirty(BETA)).toBe(false);
  expect(dirty.editorFor(BETA)).toBeNull();
  expect(dirty.unpark(BETA)).toBeNull();
  expect(tabTexts(pane).some((t) => t.includes("gamma.ts"))).toBe(true);
  expect(tabTexts(pane).some((t) => t.includes("beta.ts"))).toBe(false);

  const waiting = editors.waiting.get(GAMMA);
  expect(waiting, "the moved state waited under the new path").toBeTruthy();
  await expect(waiting?.save()).resolves.toBe(false);
  expect(first?.save).not.toHaveBeenCalled();
});

test("save_as_retargets_one_tab_through_the_props", async () => {
  const pane = await withEdit();
  await openFromTree(ALPHA, false);
  const onRetargetTab = editors.props.get(BETA)?.onRetargetTab;
  expect(onRetargetTab, "the viewer slot gets onRetargetTab").toBeTypeOf("function");
  await act(async () => {
    onRetargetTab?.(BETA, "/r/src/beta-copy.ts");
  });
  expect(await editorBox("/r/src/beta-copy.ts")).toHaveValue(UNSAVED);
  expect(slots(BETA)).toHaveLength(0);
  expect(slots(ALPHA), "only that tab").toHaveLength(1);
  expect(dirty.isDirty("/r/src/beta-copy.ts")).toBe(true);
  expect(dirty.isDirty(BETA)).toBe(false);
  expect(tabTexts(pane).filter((t) => t.includes("alpha.ts"))).toHaveLength(1);

  const view = read("app/ui/src/viewer/ViewerView.tsx");
  expect(view, "ViewerView passes it to the editor").toContain("onRetargetTab");
});

test("save_as_reaches_the_focused_editor", async () => {
  expect(
    actionFor({ key: "s", metaKey: true, ctrlKey: false, shiftKey: true, altKey: false }, "mac"),
  ).toBe("saveAs");
  expect(
    actionFor({ key: "S", metaKey: true, ctrlKey: false, shiftKey: true, altKey: false }, "mac"),
  ).toBe("saveAs");
  expect(
    actionFor({ key: "S", metaKey: false, ctrlKey: true, shiftKey: true, altKey: false }, "other"),
  ).toBe("saveAs");
  expect(
    actionFor({ key: "s", metaKey: true, ctrlKey: false, shiftKey: false, altKey: false }, "mac"),
  ).not.toBe("saveAs");

  await withEdit();
  const handle = editors.handles.get(BETA);
  expect(handle).toBeDefined();
  press("S", "KeyS", { metaKey: true, shiftKey: true });
  await settle();
  expect(handle?.saveAs).toHaveBeenCalledTimes(1);
  press("S", "KeyS", { ctrlKey: true, shiftKey: true });
  await settle();
  expect(handle?.saveAs, "Ctrl on macOS is not the key").toHaveBeenCalledTimes(1);
  await act(async () => {
    await new Promise((r) => setTimeout(r, 350));
  });
  menu("saveAs");
  await settle();
  expect(handle?.saveAs, "File → Save As…").toHaveBeenCalledTimes(2);
  expect(handle?.save).not.toHaveBeenCalled();
  expect(await editorBox(BETA)).toHaveValue(UNSAVED);

  const menuRs = read("app/src-tauri/src/menu.rs");
  expect(menuRs).toContain("Save As…");
  expect(menuRs).toMatch(/"saveAs"|saveAs/);
});
