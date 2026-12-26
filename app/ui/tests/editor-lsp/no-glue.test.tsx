import { cleanup, waitFor } from "@testing-library/react";
import { afterEach, beforeAll, beforeEach, expect, test, vi } from "vitest";
import { stubLayout } from "../helpers/editor";
import { lspDoc, mocked, mountEditor, pause, resetApi } from "./harness";

const glue = vi.hoisted(() => ({ loaded: vi.fn() }));

vi.mock("../../src/editor/lsp/editorLanguage", async (importOriginal) => {
  glue.loaded();
  return await importOriginal<typeof import("../../src/editor/lsp/editorLanguage")>();
});
vi.mock("../../src/editor/editorApi", async () => (await import("./mocks")).editorApiMock());
vi.mock("@tauri-apps/api/event", async (importOriginal) => ({
  ...(await importOriginal<typeof import("@tauri-apps/api/event")>()),
  ...(await import("./mocks")).eventMock(),
}));
vi.mock("@tauri-apps/api/core", async (importOriginal) => ({
  ...(await importOriginal<typeof import("@tauri-apps/api/core")>()),
  invoke: vi.fn(() => new Promise(() => {})),
}));
vi.mock("../../src/viewer/tokens/tokenize", async (importOriginal) => ({
  ...(await importOriginal<typeof import("../../src/viewer/tokens/tokenize")>()),
  tokenize: vi.fn(() => new Promise(() => {})),
}));

beforeAll(stubLayout);
beforeEach(resetApi);
afterEach(cleanup);

test("no_server_loads_no_glue", async () => {
  mocked("lspOpen").mockResolvedValue(lspDoc("none"));
  await mountEditor();
  await waitFor(() => expect(mocked("lspOpen")).toHaveBeenCalledTimes(1));
  await pause(400);
  expect(glue.loaded).not.toHaveBeenCalled();
  cleanup();

  mocked("lspOpen").mockResolvedValue(lspDoc("starting"));
  await mountEditor({ file: { id: "fake-view-2", path: "/fake/project/other.py" } });
  await waitFor(() => expect(glue.loaded).toHaveBeenCalledTimes(1));
});
