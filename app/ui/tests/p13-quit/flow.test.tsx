import { cleanup, fireEvent, screen, waitFor, within } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { dirtyEditor, forgetEditors } from "../edit-routing/editors";
import {
  ALPHA,
  activity,
  BETA,
  button,
  dialogText,
  resetEditorApi,
  resetSeen,
} from "../edit-routing/helpers";
import { installMatchMedia, tauri } from "../theme/harness";
import { resetViewerApi, seed, settle, usePlatform } from "../viewer-routing/helpers";
import { mocks, resetApi } from "../workspace/helpers";
import { KEEP, p13Api, quitWith, ref, title } from "./helpers";

vi.mock("@xterm/xterm", async () => (await import("../workspace/helpers")).xtermMock());
vi.mock("@xterm/addon-fit", async () => (await import("../workspace/helpers")).fitMock());
vi.mock("../../src/api", async () => (await import("../edit-routing/helpers")).createEditApiMock());
vi.mock("@tauri-apps/api/event", async (importOriginal) => ({
  ...(await importOriginal<object>()),
  ...(await import("../edit-routing/helpers")).eventMock(),
}));
vi.mock("../../src/viewer/ViewerSlot", async () =>
  (await import("../edit-routing/helpers")).viewerSlotMock(),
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

beforeEach(() => {
  resetApi();
  resetViewerApi();
  resetEditorApi();
  resetSeen();
  p13Api();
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
});

const oneChat = () => seed([{ tabs: ["chat:k1"], active: "chat:k1" }], 0, [["k1", "/r"]]);

const sessionsDialog = (n: number) => screen.findByRole("alertdialog", { name: title(n) });

const noSessionsDialog = () =>
  expect(screen.queryByRole("alertdialog", { name: /not finished/ })).toBeNull();

const gone = (n: number) =>
  waitFor(() => expect(screen.queryByRole("alertdialog", { name: title(n) })).toBeNull());

test("unsaved_then_sessions", async () => {
  await oneChat();
  const alpha = dirtyEditor(ALPHA);
  const beta = dirtyEditor(BETA);

  await quitWith(2, [ref(1), ref(2, "waiting")]);
  expect(await screen.findByText(dialogText(2))).toBeInTheDocument();
  noSessionsDialog();

  fireEvent.click(button("Discard"));
  const dialog = await sessionsDialog(2);
  expect(alpha.discard).toHaveBeenCalled();
  expect(beta.discard).toHaveBeenCalled();
  await waitFor(() => expect(screen.queryByText(dialogText(2))).toBeNull());
  expect(mocks.editorExit).not.toHaveBeenCalled();

  fireEvent.click(within(dialog).getByRole("button", { name: "Quit" }));
  await waitFor(() => expect(mocks.editorExit).toHaveBeenCalledTimes(1));

  cleanup();
  forgetEditors();
  await oneChat();
  dirtyEditor(ALPHA);
  dirtyEditor(BETA);
  await quitWith(2, [ref(1)]);
  await screen.findByText(dialogText(2));
  fireEvent.click(button(/^(Keep editing|Cancel)$/));
  await waitFor(() => expect(screen.queryByText(dialogText(2))).toBeNull());
  await settle();
  noSessionsDialog();
  expect(mocks.editorExit).toHaveBeenCalledTimes(1);
});

test("keep_working_is_the_default", async () => {
  await oneChat();
  const files = activity().getByRole("button", { name: "Files" });

  for (const key of ["Enter", "Escape"]) {
    files.focus();
    expect(files).toHaveFocus();
    await quitWith(0, [ref(1), ref(2)]);
    const dialog = await sessionsDialog(2);
    const keep = within(dialog).getByRole("button", { name: KEEP });
    await waitFor(() => expect(keep).toHaveFocus());
    fireEvent.keyDown(keep, { key, code: key });
    await gone(2);
    await waitFor(() => expect(files, `focus back after ${key}`).toHaveFocus());
  }

  files.focus();
  await quitWith(0, [ref(1)]);
  const dialog = await sessionsDialog(1);
  fireEvent.click(within(dialog).getByRole("button", { name: KEEP }));
  await gone(1);
  await waitFor(() => expect(files).toHaveFocus());

  await settle();
  expect(mocks.editorExit).not.toHaveBeenCalled();
});

test("quit_quits", async () => {
  await oneChat();
  await quitWith(0, [ref(1)]);
  const dialog = await sessionsDialog(1);
  fireEvent.click(within(dialog).getByRole("button", { name: "Quit" }));
  await waitFor(() => expect(mocks.editorExit).toHaveBeenCalledTimes(1));
  await settle();
  expect(mocks.editorExit).toHaveBeenCalledTimes(1);

  cleanup();
  await oneChat();
  await quitWith(0, []);
  await waitFor(() => expect(mocks.editorExit).toHaveBeenCalledTimes(2));
  noSessionsDialog();
});
