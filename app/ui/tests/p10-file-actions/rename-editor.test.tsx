import { cleanup, waitFor } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import * as api from "../../src/api";
import * as dirty from "../../src/editor/dirty";
import * as editorApi from "../../src/editor/editorApi";
import {
  BASE,
  docText,
  edit,
  editorText,
  fakeFile,
  forgetEditors,
  mount as mountEditor,
  resetMocks as resetEditorMocks,
  save,
} from "../editor/support";
import {
  clearDirty,
  file,
  findItem,
  openFolder,
  ROOT,
  resetMocks as resetTreeMocks,
  serveStatus,
} from "../explorer/helpers";
import {
  abs,
  contextChoose,
  disk,
  enter,
  fieldNamed,
  mountTree,
  onPlatform,
  RENAME,
  typeInto,
} from "./support";

vi.hoisted(() => {
  vi.spyOn(navigator, "platform", "get").mockReturnValue("Linux x86_64");
});

vi.mock("../../src/api");
vi.mock("../../src/viewer/viewerApi");
vi.mock("../../src/editor/editorApi");
vi.mock("../../src/editor/dirty", { spy: true });
vi.mock("../../src/viewer/tokens/tokenize", async (importOriginal) => ({
  ...(await importOriginal<typeof import("../../src/viewer/tokens/tokenize")>()),
  tokenize: vi.fn(),
}));

const OLD = abs("src/beta.ts");
const NEW = abs("src/gamma.ts");

const fileAt = (path: string, id: string) =>
  fakeFile({
    id,
    path,
    name: path.slice(path.lastIndexOf("/") + 1),
    relative: path.slice(ROOT.length + 1),
    language: "ts",
  });

beforeEach(() => {
  onPlatform("linux");
  resetTreeMocks();
  resetEditorMocks();
  serveStatus([]);
});

afterEach(() => {
  cleanup();
  forgetEditors();
  for (const path of [OLD, NEW]) dirty.drop(path);
  clearDirty();
});

test("a_rename_keeps_unsaved_text", async () => {
  const levels = disk();
  vi.mocked(editorApi.filesRename).mockImplementation((_cwd, from, to) => {
    levels.src = levels.src.map((e) => (e.name === "beta.ts" ? file("gamma.ts") : e));
    return Promise.resolve({ kind: "done", from: abs(from), to: abs(to) });
  });
  vi.mocked(editorApi.editorOpen).mockResolvedValue(editorText("kept\n"));
  vi.mocked(api.viewerOpen).mockImplementation((path: string) =>
    Promise.resolve(fileAt(path, path === NEW ? "fake-edit-moved" : "fake-edit-old")),
  );

  const first = await mountEditor(
    { path: OLD, file: fileAt(OLD, "fake-edit-1"), cwd: ROOT },
    { until: "kept\n" },
  );
  edit("unsaved\n");
  await waitFor(() => expect(dirty.isDirty(OLD)).toBe(true));

  let second: ReturnType<typeof mountEditor> | null = null;
  // As the workspace wires the slot: the dirty state moves first, then the tab takes the new path.
  const onRetarget = vi.fn((from: string, to: string) => {
    dirty.move(from, to);
    first.unmount();
    second = mountEditor({ path: to, file: fileAt(to, "fake-edit-moved"), cwd: ROOT });
  });
  mountTree({ onRetarget });
  await openFolder("src");
  await findItem("beta.ts");

  await contextChoose("beta.ts", RENAME);
  const field = await fieldNamed("New name for beta.ts");
  typeInto(field, "gamma.ts");
  enter(field);

  await waitFor(() => expect(onRetarget).toHaveBeenCalledWith(OLD, NEW));
  await waitFor(() => expect(second).not.toBeNull());
  await second;
  await waitFor(() => expect(docText()).toBe("kept\nunsaved\n"));
  expect(dirty.isDirty(NEW)).toBe(true);
  expect(dirty.isDirty(OLD)).toBe(false);
  expect(dirty.dirtyPaths()).not.toContain(OLD);
  expect(dirty.editorFor(OLD)).toBeNull();

  vi.mocked(editorApi.editorSave).mockClear();
  expect(await save(NEW)).toBe(true);
  expect(editorApi.editorSave).toHaveBeenCalledWith(
    "fake-edit-moved",
    "kept\nunsaved\n",
    BASE.hash,
    "lf",
  );
  for (const call of vi.mocked(editorApi.editorSave).mock.calls) {
    expect(call[0]).not.toBe("fake-edit-1");
    expect(call[0]).not.toBe("fake-edit-old");
  }
  await waitFor(() => expect(dirty.isDirty(NEW)).toBe(false));
});
