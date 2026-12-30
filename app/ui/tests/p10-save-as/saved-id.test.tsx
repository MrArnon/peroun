import { act, cleanup, waitFor } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import * as api from "../../src/api";
import * as dirty from "../../src/editor/dirty";
import * as editorApi from "../../src/editor/editorApi";
import { edit, forgetEditors, handle, mount, PATH, resetMocks } from "../editor/support";

vi.mock("../../src/api");
vi.mock("../../src/viewer/viewerApi");
vi.mock("../../src/editor/editorApi");
vi.mock("../../src/editor/dirty", { spy: true });
vi.mock("../../src/viewer/tokens/tokenize", async (importOriginal) => ({
  ...(await importOriginal<typeof import("../../src/viewer/tokens/tokenize")>()),
  tokenize: vi.fn(),
}));

const COPY = "/fake/project/copy-of-sample.ts";

beforeEach(resetMocks);

afterEach(() => {
  cleanup();
  forgetEditors();
  dirty.drop(COPY);
});

test("the_saved_files_own_id_is_closed", async () => {
  const onRetargetTab = vi.fn<(from: string, to: string) => void>();
  await mount({ onRetargetTab }, { until: "a\nb\n" });
  edit("more\n");
  vi.mocked(editorApi.editorSaveAs).mockResolvedValue({
    kind: "saved",
    id: "fake-edit-copy",
    path: COPY,
    base: { hash: "fake-hash-copy", bytes: 13, modifiedMs: 4_000 },
  });
  vi.mocked(api.viewerClose).mockRejectedValue("Fake: already closed");

  await act(async () => {
    await handle(PATH).saveAs?.();
  });

  await waitFor(() => expect(onRetargetTab).toHaveBeenCalledWith(PATH, COPY));
  expect(api.viewerClose).toHaveBeenCalledWith("fake-edit-copy");
  expect(api.viewerClose).not.toHaveBeenCalledWith("fake-edit-1");
});
