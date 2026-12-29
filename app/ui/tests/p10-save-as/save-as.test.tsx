import { act, cleanup, waitFor } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import type { EditBase } from "../../src/api";
import * as dirty from "../../src/editor/dirty";
import * as editorApi from "../../src/editor/editorApi";
import {
  BASE,
  docText,
  edit,
  editorText,
  fakeFile,
  forgetEditors,
  handle,
  mount,
  PATH,
  resetMocks,
  save,
} from "../editor/support";

vi.mock("../../src/api");
vi.mock("../../src/viewer/viewerApi");
vi.mock("../../src/editor/editorApi");
vi.mock("../../src/editor/dirty", { spy: true });
vi.mock("../../src/viewer/tokens/tokenize", async (importOriginal) => ({
  ...(await importOriginal<typeof import("../../src/viewer/tokens/tokenize")>()),
  tokenize: vi.fn(),
}));

const COPY = "/fake/project/copy-of-sample.ts";
const COPY_BASE: EditBase = { hash: "fake-hash-copy", bytes: 13, modifiedMs: 4_000 };

beforeEach(resetMocks);

afterEach(() => {
  cleanup();
  forgetEditors();
  dirty.drop(COPY);
});

async function saveAs(path = PATH) {
  const h = handle(path);
  expect(typeof h.saveAs).toBe("function");
  await act(async () => {
    await h.saveAs?.();
  });
}

const bodyText = () => document.body.textContent ?? "";

test("save_as_retargets_this_tab_only", async () => {
  const onRetargetTab = vi.fn<(from: string, to: string) => void>();
  const view = await mount({ onRetargetTab }, { until: "a\nb\n" });
  edit("more\n");
  await waitFor(() => expect(dirty.isDirty(PATH)).toBe(true));
  vi.mocked(editorApi.editorSaveAs).mockResolvedValue({
    kind: "saved",
    id: "fake-edit-copy",
    path: COPY,
    base: COPY_BASE,
  });

  await saveAs();

  expect(editorApi.editorSaveAs).toHaveBeenCalledTimes(1);
  const [id, text, lineEnds, dirtyList] = vi.mocked(editorApi.editorSaveAs).mock.calls[0];
  expect(id).toBe("fake-edit-1");
  expect(text).toBe("a\nb\nmore\n");
  expect(lineEnds).toBe("lf");
  expect(dirtyList).toContain(PATH);
  await waitFor(() => expect(onRetargetTab).toHaveBeenCalledTimes(1));
  expect(onRetargetTab).toHaveBeenCalledWith(PATH, COPY);
  expect(editorApi.editorSave).not.toHaveBeenCalled();

  vi.mocked(editorApi.editorOpen).mockResolvedValue(
    editorText("a\nb\nmore\n", { base: COPY_BASE }),
  );
  view.rerender({
    path: COPY,
    file: fakeFile({
      id: "fake-edit-copy",
      path: COPY,
      name: "copy-of-sample.ts",
      relative: "copy-of-sample.ts",
    }),
  });
  await waitFor(() => expect(docText()).toBe("a\nb\nmore\n"));
  await waitFor(() => expect(dirty.isDirty(COPY)).toBe(false));

  edit("last\n");
  await waitFor(() => expect(dirty.isDirty(COPY)).toBe(true));
  expect(await save(COPY)).toBe(true);
  expect(editorApi.editorSave).toHaveBeenCalledTimes(1);
  expect(editorApi.editorSave).toHaveBeenCalledWith(
    "fake-edit-copy",
    "a\nb\nmore\nlast\n",
    COPY_BASE.hash,
    "lf",
  );
  expect(onRetargetTab).toHaveBeenCalledTimes(1);
});

test("cancelled_save_as_does_nothing", async () => {
  const onRetargetTab = vi.fn<(from: string, to: string) => void>();
  const refuse = vi.fn().mockResolvedValue(false);
  await mount({ onRetargetTab, beforeSave: refuse }, { until: "a\nb\n" });
  edit("c");
  await waitFor(() => expect(dirty.isDirty(PATH)).toBe(true));

  await saveAs();
  expect(refuse).toHaveBeenCalledWith("a\nb\nc", "lf");
  expect(editorApi.editorSaveAs).not.toHaveBeenCalled();
  cleanup();
  forgetEditors();

  await mount({ onRetargetTab }, { until: "a\nb\n" });
  edit("c");
  await waitFor(() => expect(dirty.isDirty(PATH)).toBe(true));
  vi.mocked(editorApi.editorSaveAs).mockResolvedValue({ kind: "cancelled" });
  await saveAs();
  expect(editorApi.editorSaveAs).toHaveBeenCalledTimes(1);
  expect(editorApi.editorSaveAs).toHaveBeenCalledWith(
    "fake-edit-1",
    "a\nb\nc",
    "lf",
    expect.arrayContaining([PATH]),
  );
  expect(docText()).toBe("a\nb\nc");
  expect(dirty.isDirty(PATH)).toBe(true);
  expect(onRetargetTab).not.toHaveBeenCalled();
  expect(editorApi.editorSave).not.toHaveBeenCalled();
  expect(bodyText()).not.toMatch(/Fake/);

  const reason = "Fake: that folder is not one Peroun knows";
  vi.mocked(editorApi.editorSaveAs).mockRejectedValue(reason);
  await saveAs();
  await waitFor(() => expect(bodyText()).toContain(reason));
  expect(docText()).toBe("a\nb\nc");
  expect(dirty.isDirty(PATH)).toBe(true);
  expect(onRetargetTab).not.toHaveBeenCalled();
  expect(editorApi.editorSave).not.toHaveBeenCalled();

  expect(await save()).toBe(true);
  expect(editorApi.editorSave).toHaveBeenCalledWith("fake-edit-1", "a\nb\nc", BASE.hash, "lf");
});
