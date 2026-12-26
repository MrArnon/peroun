import { act, cleanup, fireEvent, screen, waitFor, within } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { dirtyPaths, isDirty } from "../../src/editor/dirty";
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
import { dirtyEditor, forgetEditors } from "./editors";
import {
  ALPHA,
  BETA,
  button,
  DONT_SAVE,
  dialogText,
  emit,
  press,
  QUIT,
  quitRequested,
  resetEditorApi,
  resetSeen,
  viewerProps,
} from "./helpers";

vi.mock("@xterm/xterm", async () => (await import("../workspace/helpers")).xtermMock());
vi.mock("@xterm/addon-fit", async () => (await import("../workspace/helpers")).fitMock());
vi.mock("../../src/api", async () => (await import("./helpers")).createEditApiMock());
vi.mock("@tauri-apps/api/event", async (importOriginal) => ({
  ...(await importOriginal<object>()),
  ...(await import("./helpers")).eventMock(),
}));
vi.mock("../../src/viewer/ViewerSlot", async () => (await import("./helpers")).viewerSlotMock());
vi.mock("../../src/explorer/ExplorerSlot", async () =>
  (await import("./helpers")).explorerSlotMock(),
);
vi.mock("../../src/search/SearchSlot", async () => (await import("./helpers")).searchSlotMock());
vi.mock("../../src/quickopen/QuickOpenSlot", async () =>
  (await import("./helpers")).quickOpenSlotMock(),
);

await import("../../src/api");

vi.setConfig({ testTimeout: 20_000 });

const MIXED = "beta.ts mixes line ends; open it to choose";
const ASK_BETA = "Save changes to beta.ts?";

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

const openBeta = async (pane: HTMLElement) => {
  fireEvent.click(tabs(pane)[0]);
  const links = within(pane).queryAllByRole("link", { name: "src/beta.ts:42" });
  if (links.length === 0) say("k1", "Look at src/beta.ts:42 for the fake bug.");
  fireEvent.click(links[0] ?? (await findLink(pane, "src/beta.ts:42")));
  await shownSlot(BETA);
  await waitFor(() =>
    expect(within(pane).getByRole("tab", { name: /beta\.ts/ })).toHaveAttribute(
      "aria-selected",
      "true",
    ),
  );
};

const closeKey = () => press("w", "KeyW", { metaKey: true });

const gone = (text: string | RegExp) => waitFor(() => expect(screen.queryByText(text)).toBeNull());

const noDialog = () => {
  expect(screen.queryByText(/Save changes to/)).toBeNull();
  expect(screen.queryByText(/files? ha(s|ve) unsaved changes/)).toBeNull();
};

test("count_is_reported_at_mount", async () => {
  await oneChat();
  await waitFor(() => expect(mocks.editorDirty).toHaveBeenCalledWith(0));
  await settle();
  expect(mocks.editorDirty).toHaveBeenCalledTimes(1);
});

test("dirty_count_reaches_the_core", async () => {
  await oneChat();
  await waitFor(() => expect(mocks.editorDirty).toHaveBeenCalledWith(0));
  dirtyEditor(ALPHA);
  await waitFor(() => expect(mocks.editorDirty).toHaveBeenLastCalledWith(1));
  dirtyEditor(BETA);
  await waitFor(() => expect(mocks.editorDirty).toHaveBeenLastCalledWith(2));
  await settle();
  expect(mocks.editorDirty.mock.calls).toEqual([[0], [1], [2]]);
});

test("quit_with_nothing_dirty_exits_at_once", async () => {
  await oneChat();
  await quitRequested();
  await waitFor(() => expect(mocks.editorExit).toHaveBeenCalledTimes(1));
  await settle();
  expect(mocks.editorExit).toHaveBeenCalledTimes(1);
  noDialog();
});

test("quit_request_asks_and_answers_the_core", async () => {
  await oneChat();
  const alpha = dirtyEditor(ALPHA);
  const beta = dirtyEditor(BETA);

  await quitRequested();
  expect(await screen.findByText(dialogText(2))).toBeInTheDocument();
  fireEvent.click(button("Cancel"));
  await gone(dialogText(2));
  await settle();
  expect(mocks.editorExit).not.toHaveBeenCalled();
  expect(alpha.save).not.toHaveBeenCalled();
  expect(beta.save).not.toHaveBeenCalled();
  expect(alpha.discard).not.toHaveBeenCalled();

  beta.save.mockResolvedValue(false);
  await emit(QUIT);
  await screen.findByText(dialogText(2));
  fireEvent.click(button("Save All"));
  await waitFor(() => expect(beta.save).toHaveBeenCalledTimes(1));
  await settle();
  expect(mocks.editorExit).not.toHaveBeenCalled();
  expect(screen.getByText(dialogText(2))).toBeInTheDocument();

  fireEvent.click(button("Discard"));
  await waitFor(() => expect(mocks.editorExit).toHaveBeenCalledTimes(1));
  expect(alpha.discard).toHaveBeenCalled();
  expect(beta.discard).toHaveBeenCalled();
  await gone(dialogText(2));

  forgetEditors();
  const again = [dirtyEditor(ALPHA), dirtyEditor(BETA)];
  await emit(QUIT);
  await screen.findByText(dialogText(2));
  fireEvent.click(button("Save All"));
  await waitFor(() => expect(mocks.editorExit).toHaveBeenCalledTimes(2));
  for (const handle of again) expect(handle.save).toHaveBeenCalledTimes(1);
  for (const handle of again) expect(handle.discard).not.toHaveBeenCalled();
});

test("blocked_files_are_named", async () => {
  const [pane] = await oneChat();
  await openBeta(pane);
  const alpha = dirtyEditor(ALPHA);
  const beta = dirtyEditor(BETA, { saves: false, blocked: MIXED });

  await quitRequested();
  await screen.findByText(dialogText(2));
  fireEvent.click(button("Save All"));
  expect(await screen.findByText(new RegExp(MIXED))).toBeInTheDocument();
  expect(screen.getByText(dialogText(2))).toBeInTheDocument();
  await settle();
  expect(mocks.editorExit).not.toHaveBeenCalled();
  expect(alpha.save).toHaveBeenCalledTimes(1);
  fireEvent.click(button("Cancel"));
  await gone(new RegExp(MIXED));

  closeKey();
  await screen.findByText(ASK_BETA);
  fireEvent.click(button("Save"));
  await waitFor(() => expect(beta.save).toHaveBeenCalledTimes(2));
  expect(await screen.findByText(new RegExp(MIXED))).toBeInTheDocument();
  expect(allTabsNamed(/beta\.ts/)).toHaveLength(1);
});

test("closing_a_dirty_tab_asks", async () => {
  const [pane] = await oneChat();
  await openBeta(pane);
  const beta = dirtyEditor(BETA);

  closeKey();
  expect(await screen.findByText(ASK_BETA)).toBeInTheDocument();
  expect(button("Save")).toBeInTheDocument();
  expect(button(DONT_SAVE)).toBeInTheDocument();
  fireEvent.click(button("Cancel"));
  await gone(ASK_BETA);
  expect(allTabsNamed(/beta\.ts/)).toHaveLength(1);

  closeKey();
  await screen.findByText(ASK_BETA);
  fireEvent.keyDown(button("Cancel"), { key: "Escape", code: "Escape" });
  await gone(ASK_BETA);
  expect(allTabsNamed(/beta\.ts/)).toHaveLength(1);
  expect(beta.save).not.toHaveBeenCalled();
  expect(beta.discard).not.toHaveBeenCalled();

  beta.save.mockResolvedValueOnce(false);
  closeKey();
  await screen.findByText(ASK_BETA);
  fireEvent.click(button("Save"));
  await waitFor(() => expect(beta.save).toHaveBeenCalledTimes(1));
  await settle();
  expect(allTabsNamed(/beta\.ts/)).toHaveLength(1);
  const still = screen.queryByRole("button", { name: "Cancel" });
  if (still) fireEvent.click(still);
  await gone(ASK_BETA);

  closeKey();
  await screen.findByText(ASK_BETA);
  fireEvent.click(button("Save"));
  await waitFor(() => expect(allTabsNamed(/beta\.ts/)).toHaveLength(0));
  expect(beta.save).toHaveBeenCalledTimes(2);
  expect(isDirty(BETA)).toBe(false);

  await openBeta(pane);
  const reopened = dirtyEditor(BETA);
  closeKey();
  await screen.findByText(ASK_BETA);
  fireEvent.click(button(DONT_SAVE));
  await waitFor(() => expect(allTabsNamed(/beta\.ts/)).toHaveLength(0));
  expect(reopened.discard).toHaveBeenCalledTimes(1);
  expect(reopened.save).not.toHaveBeenCalled();
  expect(isDirty(BETA)).toBe(false);
});

const twoPanes = () =>
  seed(
    [
      { tabs: ["chat:k1"], active: "chat:k1" },
      { tabs: ["chat:k2"], active: "chat:k2" },
    ],
    0,
    [
      ["k1", "/r"],
      ["k2", "/s"],
    ],
  );

test("moving_a_dirty_tab_to_another_pane_keeps_it", async () => {
  const [left, right] = await twoPanes();
  await openBeta(left);
  act(() => viewerProps(BETA).onMode?.("edit", 42));
  await waitFor(() => expect(viewerProps(BETA).mode).toBe("edit"));
  const beta = dirtyEditor(BETA);

  const tab = within(left).getByRole("tab", { name: /beta\.ts/ });
  act(() => tab.focus());
  fireEvent.keyDown(tab, { key: "ArrowRight", altKey: true, shiftKey: true });
  await waitFor(() => expect(within(right).getByRole("tab", { name: /beta\.ts/ })).toBeTruthy());
  expect(within(left).queryByRole("tab", { name: /beta\.ts/ })).toBeNull();
  await settle();
  expect(dirtyPaths()).toContain(BETA);
  expect(viewerProps(BETA).mode).toBe("edit");
  noDialog();
  expect(beta.discard).not.toHaveBeenCalled();
  expect(beta.save).not.toHaveBeenCalled();

  fireEvent.click(within(right).getByRole("button", { name: "Close beta.ts" }));
  expect(await screen.findByText(ASK_BETA)).toBeInTheDocument();
});

test("closing_a_pane_asks_once", async () => {
  const [, right] = await twoPanes();
  fireEvent.click(tabs(right)[0]);
  say("k2", "Compare src/beta.ts:42 with a.ts:3 please.");
  fireEvent.click(await findLink(right, "src/beta.ts:42"));
  await shownSlot("/s/src/beta.ts");
  fireEvent.click(tabs(right)[0]);
  fireEvent.click(await findLink(right, "a.ts:3"));
  await shownSlot("/s/a.ts");
  await waitFor(() => expect(tabs(right)).toHaveLength(3));
  const first = dirtyEditor("/s/src/beta.ts");
  const second = dirtyEditor("/s/a.ts");

  fireEvent.click(screen.getByRole("button", { name: "Close pane 2" }));
  await screen.findByText(dialogText(2));
  expect(screen.getAllByText(dialogText(2))).toHaveLength(1);
  expect(screen.queryByText(/Save changes to/)).toBeNull();
  fireEvent.click(button("Cancel"));
  await gone(dialogText(2));
  expect(screen.getByRole("region", { name: "Pane 2" })).toBeInTheDocument();
  expect(tabs(right)).toHaveLength(3);

  fireEvent.click(screen.getByRole("button", { name: "Close pane 2" }));
  await screen.findByText(dialogText(2));
  fireEvent.click(button("Discard"));
  await waitFor(() => expect(screen.queryByRole("region", { name: "Pane 2" })).toBeNull());
  expect(first.discard).toHaveBeenCalledTimes(1);
  expect(second.discard).toHaveBeenCalledTimes(1);
  expect(first.save).not.toHaveBeenCalled();
  expect(dirtyPaths()).toEqual([]);
});
