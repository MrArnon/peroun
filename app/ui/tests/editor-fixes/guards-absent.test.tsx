import { cleanup, fireEvent, screen, waitFor } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { drop, type EditorHandle, onQuitRefused, park } from "../../src/editor/dirty";
import { dirtyEditor, fakeEditor, forgetEditors } from "../edit-routing/editors";
import {
  BETA,
  emit,
  listening,
  press,
  QUIT,
  resetEditorApi,
  resetSeen,
} from "../edit-routing/helpers";
import { installMatchMedia, tauri } from "../theme/harness";
import {
  allTabsNamed,
  findLink,
  resetViewerApi,
  say,
  seed,
  settle,
  shownSlot,
  tabs,
  usePlatform,
} from "../viewer-routing/helpers";
import { mocks, resetApi } from "../workspace/helpers";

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
vi.mock("../../src/workspace/edits", () => {
  throw new Error("fake chunk failure");
});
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

const openFile = async (pane: HTMLElement, link: string, path: string) => {
  fireEvent.click(tabs(pane)[0]);
  say("k1", `Look at ${link} for the fake bug.`);
  fireEvent.click(await findLink(pane, link));
  await shownSlot(path);
};

test("without_the_guards_a_dirty_tab_is_not_closed", async () => {
  const [pane] = await oneChat();
  await openFile(pane, "src/beta.ts:42", BETA);
  const beta = dirtyEditor(BETA);
  press("w", "KeyW", { metaKey: true });
  expect(
    await screen.findByText(/Close stopped to keep unsaved text in beta\.ts/),
  ).toBeInTheDocument();
  await settle();
  expect(allTabsNamed(/beta\.ts/)).toHaveLength(1);
  expect(beta.discard).not.toHaveBeenCalled();
});

test("without_the_guards_a_clean_tab_still_closes", async () => {
  const [pane] = await oneChat();
  await openFile(pane, "src/beta.ts:42", BETA);
  fakeEditor(BETA);
  press("w", "KeyW", { metaKey: true });
  await waitFor(() => expect(allTabsNamed(/beta\.ts/)).toHaveLength(0));
  expect(screen.queryByText(/Close stopped/)).toBeNull();
});

test("without_the_guards_the_core_still_holds_the_quit_and_editors_hear_of_it", async () => {
  await oneChat();
  const refused = vi.fn();
  const stop = onQuitRefused(refused);
  dirtyEditor(BETA);
  await waitFor(() => expect(mocks.editorDirty).toHaveBeenLastCalledWith(1));
  await waitFor(() => expect(listening(QUIT)).toBe(true));
  await emit(QUIT);
  expect(refused).toHaveBeenCalledTimes(1);
  expect(mocks.editorExit).not.toHaveBeenCalled();
  stop();
});

const LOST = "Part of Peroun could not load. Save your work with Copy text and restart Peroun.";
const lostLine = () => screen.findByText(LOST, { exact: false });
const dismiss = async () => {
  fireEvent.click(await screen.findByRole("button", { name: "Dismiss" }));
  await waitFor(() => expect(screen.queryByText(LOST, { exact: false })).toBeNull());
};

test("a_failed_load_of_the_guards_says_so", async () => {
  await oneChat();
  expect(await lostLine()).toBeInTheDocument();
});

test("without_the_guards_save_and_save_all_say_so", async () => {
  await oneChat();
  await dismiss();
  dirtyEditor(BETA);
  press("s", "KeyS", { metaKey: true });
  expect(await lostLine()).toBeInTheDocument();
  await dismiss();
  press("s", "KeyS", { metaKey: true, altKey: true });
  expect(await lostLine()).toBeInTheDocument();
});

test("without_the_guards_a_refused_quit_names_the_files_in_the_workspace", async () => {
  await oneChat();
  await dismiss();
  dirtyEditor(BETA);
  await waitFor(() => expect(listening(QUIT)).toBe(true));
  await emit(QUIT);
  expect(
    await screen.findByText(/Quit stopped to keep unsaved text in beta\.ts/),
  ).toBeInTheDocument();
  expect(mocks.editorExit).not.toHaveBeenCalled();
});

test("without_the_guards_parked_text_keeps_its_tab", async () => {
  const [pane] = await oneChat();
  await openFile(pane, "src/beta.ts:42", BETA);
  const held: EditorHandle = { save: async () => false, discard: () => {}, blocked: () => null };
  park(BETA, { text: "fake parked text" }, held);
  press("w", "KeyW", { metaKey: true });
  expect(
    await screen.findByText(/Close stopped to keep unsaved text in beta\.ts/),
  ).toBeInTheDocument();
  await settle();
  expect(allTabsNamed(/beta\.ts/)).toHaveLength(1);
  drop(BETA);
});
