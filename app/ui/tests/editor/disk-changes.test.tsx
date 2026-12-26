import { undoDepth } from "@codemirror/commands";
import { act, cleanup, fireEvent, screen, waitFor } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import * as dirty from "../../src/editor/dirty";
import * as editorApi from "../../src/editor/editorApi";
import * as viewerApi from "../../src/viewer/viewerApi";
import {
  add,
  alertWith,
  BASE,
  button,
  cancelIn,
  cm,
  confirmIn,
  ctx,
  DISK,
  del,
  dialogWith,
  diff,
  docText,
  edit,
  editorText,
  flush,
  forgetEditors,
  hunk,
  mount,
  PATH,
  queryAlertWith,
  resetMocks,
  SAVED,
  save,
  stampOf,
} from "./support";

vi.mock("../../src/api");
vi.mock("../../src/viewer/viewerApi");
vi.mock("../../src/editor/editorApi");
vi.mock("../../src/editor/dirty", { spy: true });
vi.mock("../../src/viewer/tokens/tokenize", async (importOriginal) => ({
  ...(await importOriginal<typeof import("../../src/viewer/tokens/tokenize")>()),
  tokenize: vi.fn(),
}));

beforeEach(resetMocks);

afterEach(() => {
  cleanup();
  forgetEditors();
});

const ON_DISK = "The file changed on disk";
const GONE = "The file was moved or deleted";

async function dirtyEditor() {
  vi.mocked(editorApi.editorOpen).mockResolvedValue(editorText("mine\n"));
  const mounted = await mount({}, { until: "mine\n" });
  edit("more\n");
  await waitFor(() => expect(dirty.isDirty(PATH)).toBe(true));
  return mounted;
}

async function conflicted() {
  const mounted = await dirtyEditor();
  vi.mocked(editorApi.editorSave).mockResolvedValueOnce({ kind: "conflict", disk: DISK });
  expect(await save()).toBe(false);
  const bar = await alertWith(ON_DISK);
  return { ...mounted, bar };
}

test("conflict_shows_the_bar", async () => {
  const { bar } = await conflicted();
  expect(button("Show changes", bar)).toBeInTheDocument();
  expect(button("Reload", bar)).toBeInTheDocument();
  expect(button("Keep mine", bar)).toBeInTheDocument();
  expect(docText()).toBe("mine\nmore\n");
  expect(dirty.isDirty(PATH)).toBe(true);
  expect(editorApi.editorOpen).toHaveBeenCalledTimes(1);
  expect(editorApi.editorSave).toHaveBeenCalledTimes(1);
  expect(screen.queryByRole("dialog")).toBeNull();
});

test("keep_mine_saves_with_the_disk_hash", async () => {
  const { bar } = await conflicted();
  fireEvent.click(button("Keep mine", bar));
  const box = await dialogWith("Replace the file on disk with your text?");
  expect(editorApi.editorSave).toHaveBeenCalledTimes(1);
  confirmIn(box);
  await waitFor(() => expect(editorApi.editorSave).toHaveBeenCalledTimes(2));
  expect(vi.mocked(editorApi.editorSave).mock.calls[1]).toEqual([
    "fake-edit-1",
    "mine\nmore\n",
    DISK.hash,
    "lf",
  ]);
});

test("reload_drops_changes_after_asking", async () => {
  const { bar } = await conflicted();
  vi.mocked(editorApi.editorOpen).mockResolvedValue(editorText("from disk\n", { base: DISK }));

  fireEvent.click(button("Reload", bar));
  let box = await dialogWith("Drop your unsaved changes?");
  cancelIn(box);
  await waitFor(() => expect(screen.queryByText("Drop your unsaved changes?")).toBeNull());
  await flush();
  expect(docText()).toBe("mine\nmore\n");
  expect(dirty.isDirty(PATH)).toBe(true);
  expect(editorApi.editorOpen).toHaveBeenCalledTimes(1);

  fireEvent.click(button("Reload", await alertWith(ON_DISK)));
  box = await dialogWith("Drop your unsaved changes?");
  confirmIn(box);
  await waitFor(() => expect(docText()).toBe("from disk\n"));
  await waitFor(() => expect(dirty.isDirty(PATH)).toBe(false));
  expect(queryAlertWith(ON_DISK)).toBeNull();
});

test("show_changes_opens_the_compare_dialog", async () => {
  vi.mocked(editorApi.editorCompare).mockResolvedValue(
    diff([hunk([ctx("mine", 1, 1), del("old line", 2), add("new line", 2)], "@@ -1,2 +1,2 @@")]),
  );
  const { bar } = await conflicted();
  fireEvent.click(button("Show changes", bar));
  const dialog = await screen.findByRole("dialog", { name: "Changes on disk" });
  expect(editorApi.editorCompare).toHaveBeenCalledWith("fake-edit-1", "mine\nmore\n", "lf");
  await waitFor(() => expect(dialog.querySelector(".diff-line.diff-del")).not.toBeNull());
  expect(dialog.querySelector(".diff-line.diff-del")?.textContent).toContain("- old line");
  expect(dialog.querySelector(".diff-line.diff-add")?.textContent).toContain("+ new line");
  expect(docText()).toBe("mine\nmore\n");
});

test("clean_editor_reloads_and_keeps_the_cursor", async () => {
  vi.mocked(editorApi.editorOpen).mockResolvedValue(editorText("one\ntwo\nthree\n"));
  const mounted = await mount({}, { until: "one\ntwo\nthree\n" });
  act(() => {
    const view = cm();
    view.dispatch({ selection: { anchor: view.state.doc.line(2).from + 2 } });
  });

  vi.mocked(viewerApi.viewerStat).mockResolvedValue(stampOf(DISK));
  vi.mocked(editorApi.editorOpen).mockResolvedValue(
    editorText("one\ntwo changed\nthree\nfour\n", { base: DISK }),
  );
  mounted.rerender({ reloadKey: 1 });
  await waitFor(() => expect(docText()).toBe("one\ntwo changed\nthree\nfour\n"));
  const view = cm();
  const head = view.state.selection.main.head;
  const line = view.state.doc.lineAt(head);
  expect(line.number).toBe(2);
  expect(head - line.from).toBe(2);
  expect(await screen.findByText(/Reloaded: the file changed on disk/)).toBeInTheDocument();
  expect(dirty.isDirty(PATH)).toBe(false);
  expect(undoDepth(view.state)).toBe(0);
});

test("own_save_does_not_reload", async () => {
  vi.mocked(editorApi.editorOpen).mockResolvedValue(editorText("mine\n"));
  const mounted = await mount({}, { until: "mine\n" });
  edit("saved part\n");
  expect(await save()).toBe(true);
  const depth = undoDepth(cm().state);
  expect(depth).toBeGreaterThan(0);

  vi.mocked(viewerApi.viewerStat).mockClear().mockResolvedValue(stampOf(SAVED));
  mounted.rerender({ reloadKey: 1 });
  await waitFor(() => expect(viewerApi.viewerStat).toHaveBeenCalledWith("fake-edit-1"));
  await flush();
  expect(editorApi.editorOpen).toHaveBeenCalledTimes(1);
  expect(docText()).toBe("mine\nsaved part\n");
  expect(undoDepth(cm().state)).toBe(depth);
});

test("turn_end_without_a_change_keeps_undo", async () => {
  const mounted = await dirtyEditor();
  const depth = undoDepth(cm().state);

  vi.mocked(viewerApi.viewerStat).mockClear().mockResolvedValue(stampOf(BASE));
  mounted.rerender({ reloadKey: 1 });
  await waitFor(() => expect(viewerApi.viewerStat).toHaveBeenCalledTimes(1));
  await flush();
  expect(editorApi.editorOpen).toHaveBeenCalledTimes(1);

  const touched = { ...BASE, modifiedMs: BASE.modifiedMs + 5_000 };
  vi.mocked(viewerApi.viewerStat).mockResolvedValue(stampOf(touched));
  vi.mocked(editorApi.editorOpen).mockResolvedValue(editorText("mine\n", { base: touched }));
  mounted.rerender({ reloadKey: 2 });
  await waitFor(() => expect(editorApi.editorOpen).toHaveBeenCalledTimes(2));
  await flush();
  expect(docText()).toBe("mine\nmore\n");
  expect(undoDepth(cm().state)).toBe(depth);
  expect(queryAlertWith(ON_DISK)).toBeNull();
  expect(dirty.isDirty(PATH)).toBe(true);

  mounted.rerender({ reloadKey: 3 });
  await waitFor(() => expect(viewerApi.viewerStat).toHaveBeenCalledTimes(3));
  await flush();
  expect(editorApi.editorOpen).toHaveBeenCalledTimes(2);
});

test("dirty_editor_shows_the_bar_only_for_another_hash", async () => {
  const mounted = await dirtyEditor();
  const same = { ...BASE, bytes: BASE.bytes + 1 };
  vi.mocked(viewerApi.viewerStat).mockResolvedValue(stampOf(same));
  vi.mocked(editorApi.editorOpen).mockResolvedValue(editorText("mine\n", { base: same }));
  mounted.rerender({ reloadKey: 1 });
  await waitFor(() => expect(editorApi.editorOpen).toHaveBeenCalledTimes(2));
  await flush();
  expect(queryAlertWith(ON_DISK)).toBeNull();

  vi.mocked(viewerApi.viewerStat).mockResolvedValue(stampOf(DISK));
  vi.mocked(editorApi.editorOpen).mockResolvedValue(editorText("theirs\n", { base: DISK }));
  mounted.rerender({ reloadKey: 2 });
  const bar = await alertWith(ON_DISK);
  expect(button("Keep mine", bar)).toBeInTheDocument();
  expect(docText()).toBe("mine\nmore\n");
  expect(dirty.isDirty(PATH)).toBe(true);
});

test("gone_file_offers_copy_and_close", async () => {
  await dirtyEditor();
  vi.mocked(editorApi.editorSave).mockResolvedValueOnce({ kind: "conflict", disk: null });
  expect(await save()).toBe(false);
  const bar = await alertWith(GONE);
  expect(button("Close", bar)).toBeInTheDocument();
  fireEvent.click(button("Copy text", bar));
  await waitFor(() => expect(navigator.clipboard.writeText).toHaveBeenCalledWith("mine\nmore\n"));
  expect(docText()).toBe("mine\nmore\n");
});

test("gone_keeps_the_text", async () => {
  const mounted = await dirtyEditor();
  mounted.rerender({ gone: true });
  const bar = await alertWith(GONE);
  expect(button("Copy text", bar)).toBeInTheDocument();
  expect(docText()).toBe("mine\nmore\n");
  expect(dirty.isDirty(PATH)).toBe(true);
});
