import { act, cleanup, fireEvent, screen, waitFor, within } from "@testing-library/react";
import { afterEach, beforeAll, beforeEach, expect, test, vi } from "vitest";
import { stubLayout } from "../helpers/editor";
import { findStatus, lspDoc, mocked, mountEditor, pause, resetApi, statusWith } from "./harness";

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

const consent = (folder: string) =>
  lspDoc("consent", { folder, root: folder, program: "/fake/bin/fake-pyls" });

test("consent_bar_turns_the_folder_on", async () => {
  const folder = "/fake/consent-a";
  mocked("lspOpen").mockResolvedValueOnce(consent(folder));
  const { file } = await mountEditor({
    file: { id: "fake-view-a1", path: `${folder}/sample.py` },
  });
  const bar = await findStatus(/Language features run/);
  expect(bar).toHaveTextContent("fake-pyls");
  expect(bar).toHaveTextContent(/may run the project's own tools/);
  expect(bar).toHaveTextContent(/Turn them on for consent-a\?/);
  const program = bar.querySelector('[title="/fake/bin/fake-pyls"]');
  expect(program).not.toBeNull();
  expect(program).toHaveTextContent("fake-pyls");
  expect(within(bar).getByRole("button", { name: "Not now" })).toBeInTheDocument();
  expect(mocked("lspSetFolder")).not.toHaveBeenCalled();

  await act(async () => fireEvent.click(within(bar).getByRole("button", { name: "Turn on" })));
  await waitFor(() => expect(mocked("lspSetFolder")).toHaveBeenCalledWith(folder, true));
  await waitFor(() => expect(mocked("lspOpen")).toHaveBeenCalledTimes(2));
  expect(mocked("lspOpen").mock.calls[1][0]).toBe(file.id);
  const setAt = mocked("lspSetFolder").mock.invocationCallOrder[0];
  expect(mocked("lspOpen").mock.invocationCallOrder[1]).toBeGreaterThan(setAt);
  await waitFor(() => expect(statusWith(/Language features run/)).toBeNull());
});

test("not_now_lasts_the_window", async () => {
  const folder = "/fake/consent-b";
  mocked("lspOpen").mockResolvedValue(consent(folder));
  await mountEditor({ file: { id: "fake-view-b1", path: `${folder}/one.py`, name: "one.py" } });
  const bar = await findStatus(/Language features run/);
  await act(async () => fireEvent.click(within(bar).getByRole("button", { name: "Not now" })));
  await waitFor(() => expect(statusWith(/Language features run/)).toBeNull());
  expect(mocked("lspSetFolder")).not.toHaveBeenCalled();
  cleanup();

  await mountEditor({ file: { id: "fake-view-b2", path: `${folder}/two.py`, name: "two.py" } });
  await waitFor(() =>
    expect(mocked("lspOpen")).toHaveBeenCalledWith("fake-view-b2", 1, expect.any(String)),
  );
  await pause(300);
  expect(statusWith(/Language features run/)).toBeNull();
  expect(screen.queryByRole("button", { name: "Not now" })).toBeNull();
});
