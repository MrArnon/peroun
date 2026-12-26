import { act, cleanup, fireEvent, screen, waitFor } from "@testing-library/react";
import { afterEach, beforeAll, beforeEach, expect, test, vi } from "vitest";
import { stubLayout } from "../helpers/editor";
import { DOC_ID, findStatus, lspDoc, mocked, mountEditor, pause, resetApi, TEXT } from "./harness";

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

test("opens_a_document_once", async () => {
  const { rerender, Editor, props } = await mountEditor();
  await waitFor(() => expect(mocked("lspOpen")).toHaveBeenCalledWith("fake-view-1", 1, TEXT));
  await findStatus(/starting python/i);
  rerender(<Editor {...props} visible={false} />);
  rerender(<Editor {...props} visible={true} />);
  await pause(200);
  expect(mocked("lspOpen")).toHaveBeenCalledTimes(1);
  cleanup();

  mocked("lspOpen").mockClear();
  await mountEditor({ open: { writable: false, readOnly: "Fake read-only reason" } });
  await pause(300);
  expect(mocked("lspOpen")).not.toHaveBeenCalled();
  cleanup();

  mocked("lspOpen").mockReset().mockResolvedValue(lspDoc("none"));
  await mountEditor();
  await waitFor(() => expect(mocked("lspOpen")).toHaveBeenCalledTimes(1));
  await pause(300);
  expect(screen.queryAllByText(/language server/i)).toHaveLength(0);
  expect(screen.queryAllByText(/starting|indexing|stopped|off for this folder/i)).toHaveLength(0);
  expect(screen.queryByRole("button", { name: "Turn on" })).toBeNull();
});

test("closing_the_editor_closes_the_document", async () => {
  const first = await mountEditor();
  await findStatus(/starting python/i);
  expect(mocked("lspClose")).not.toHaveBeenCalled();
  first.unmount();
  await waitFor(() => expect(mocked("lspClose")).toHaveBeenCalledWith(DOC_ID));

  mocked("lspClose").mockClear();
  const second = await mountEditor();
  await findStatus(/starting python/i);
  await act(async () => fireEvent.click(screen.getByRole("button", { name: "Done" })));
  expect(second.props.onMode).toHaveBeenCalledWith("file");
  await waitFor(() => expect(mocked("lspClose")).toHaveBeenCalledWith(DOC_ID));
});
