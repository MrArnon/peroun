import { act, cleanup, waitFor } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import * as api from "../../src/api";
import * as dirty from "../../src/editor/dirty";
import * as editorApi from "../../src/editor/editorApi";
import * as viewerApi from "../../src/viewer/viewerApi";
import { key } from "../helpers/editor";
import {
  alertWith,
  BASE,
  button,
  cm,
  docText,
  edit,
  editorText,
  forgetEditors,
  mount,
  PATH,
  resetMocks,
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

async function parkEdited() {
  vi.mocked(editorApi.editorOpen).mockResolvedValue(editorText("kept\n"));
  const mounted = await mount({}, { until: "kept\n" });
  edit("unsaved\n");
  await waitFor(() => expect(dirty.isDirty(PATH)).toBe(true));
  mounted.unmount();
  await waitFor(() => expect(dirty.park).toHaveBeenCalled());
  const call = vi.mocked(dirty.park).mock.calls.at(-1);
  if (!call) throw new Error("park was not called");
  expect(call[0]).toBe(PATH);
  return call[2];
}

test("dirty_editor_survives_a_remount", async () => {
  await parkEdited();
  expect(dirty.isDirty(PATH)).toBe(true);
  expect(dirty.editorFor(PATH)).not.toBeNull();

  vi.mocked(editorApi.editorOpen).mockClear();
  await mount({}, { until: "kept\nunsaved\n" });
  expect(dirty.unpark).toHaveBeenCalledWith(PATH);
  expect(editorApi.editorOpen).not.toHaveBeenCalled();
  expect(dirty.isDirty(PATH)).toBe(true);
  act(() => {
    key(cm(), "z", { mod: true });
  });
  expect(docText()).toBe("kept\n");
  await waitFor(() => expect(dirty.isDirty(PATH)).toBe(false));
  act(() => {
    key(cm(), "z", { shift: true, mod: true });
  });
  expect(docText()).toBe("kept\nunsaved\n");
  cleanup();

  expect(dirty.isDirty(PATH)).toBe(true);
  expect(await dirty.saveAll()).toBe(true);
  expect(api.viewerOpen).toHaveBeenCalledWith(PATH);
  expect(editorApi.editorSave).toHaveBeenCalledWith(
    "fake-edit-fresh",
    "kept\nunsaved\n",
    BASE.hash,
    "lf",
  );
});

test("parked_save_uses_a_fresh_id", async () => {
  const parked = await parkEdited();
  vi.mocked(editorApi.editorSave).mockClear();
  expect(await parked.save()).toBe(true);
  expect(api.viewerOpen).toHaveBeenCalledWith(PATH);
  expect(editorApi.editorSave).toHaveBeenCalledTimes(1);
  expect(editorApi.editorSave).toHaveBeenCalledWith(
    "fake-edit-fresh",
    "kept\nunsaved\n",
    BASE.hash,
    "lf",
  );
  expect(api.viewerClose).toHaveBeenCalledWith("fake-edit-fresh");
  const order = (fn: unknown) =>
    vi.mocked(fn as () => void).mock.invocationCallOrder.at(-1) ?? Number.NaN;
  expect(order(api.viewerOpen)).toBeLessThan(order(editorApi.editorSave));
  expect(order(editorApi.editorSave)).toBeLessThan(order(api.viewerClose));
  expect(editorApi.editorSave).not.toHaveBeenCalledWith(
    "fake-edit-1",
    expect.anything(),
    expect.anything(),
    expect.anything(),
  );

  vi.mocked(api.viewerOpen).mockRejectedValue("Fake: the file cannot be opened");
  vi.mocked(editorApi.editorSave).mockClear();
  expect(await parked.save()).toBe(false);
  expect(editorApi.editorSave).not.toHaveBeenCalled();
});

test("no_file_shows_the_parked_text", async () => {
  await parkEdited();
  for (const fn of [...Object.values(editorApi), ...Object.values(viewerApi), api.viewerOpen]) {
    if (vi.isMockFunction(fn)) fn.mockClear();
  }
  await mount({ path: PATH, file: null, gone: true }, { until: "kept\nunsaved\n" });
  const bar = await alertWith("The file was moved or deleted");
  expect(button("Copy text", bar)).toBeInTheDocument();
  expect(cm().state.readOnly).toBe(true);
  expect(editorApi.editorOpen).not.toHaveBeenCalled();
  for (const [name, fn] of [...Object.entries(editorApi), ...Object.entries(viewerApi)]) {
    if (vi.isMockFunction(fn)) expect(fn, name).not.toHaveBeenCalled();
  }
  expect(api.viewerOpen).not.toHaveBeenCalled();
});
