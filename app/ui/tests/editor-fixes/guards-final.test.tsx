import { cleanup, fireEvent, screen, waitFor } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { isDirty } from "../../src/editor/dirty";
import { dirtyEditor, forgetEditors } from "../edit-routing/editors";
import {
  ALPHA,
  BETA,
  button,
  dialogText,
  press,
  quitRequested,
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
vi.mock("../../src/quickopen/QuickOpenSlot", async () =>
  (await import("../edit-routing/helpers")).quickOpenSlotMock(),
);

await import("../../src/api");

vi.setConfig({ testTimeout: 20_000 });

const MIXED = "beta.ts mixes line ends; open it to choose";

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
  say("k1", "Look at src/beta.ts:42 for the fake bug.");
  fireEvent.click(await findLink(pane, "src/beta.ts:42"));
  await shownSlot(BETA);
};

test("save_all_tries_every_file_after_one_that_cannot_save", async () => {
  await oneChat();
  const beta = dirtyEditor(BETA, { saves: false, blocked: MIXED });
  const alpha = dirtyEditor(ALPHA);
  await quitRequested();
  await screen.findByText(dialogText(2));
  fireEvent.click(button("Save All"));
  expect(await screen.findByText(new RegExp(MIXED))).toBeInTheDocument();
  expect(beta.save).toHaveBeenCalledTimes(1);
  expect(alpha.save).toHaveBeenCalledTimes(1);
  expect(mocks.editorExit).not.toHaveBeenCalled();
});

test("a_save_that_fails_without_a_reason_is_named", async () => {
  await oneChat();
  dirtyEditor(BETA, { saves: false });
  dirtyEditor(ALPHA);
  await quitRequested();
  await screen.findByText(dialogText(2));
  fireEvent.click(button("Save All"));
  const dialog = await screen.findByRole("alertdialog", {
    description: "beta.ts could not be saved",
  });
  expect(dialog).toBeInTheDocument();
});

test("the_save_all_command_saves_past_a_failure", async () => {
  await oneChat();
  dirtyEditor(BETA, { saves: false });
  const alpha = dirtyEditor(ALPHA);
  press("s", "KeyS", { metaKey: true, altKey: true });
  await waitFor(() => expect(alpha.save).toHaveBeenCalledTimes(1));
  expect(isDirty(BETA)).toBe(true);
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

test("closing_a_pane_closes_the_tabs_it_asked_about", async () => {
  const [left, right] = await twoPanes();
  fireEvent.click(tabs(right)[0]);
  say("k2", "Compare src/beta.ts:42 with a.ts:3 please.");
  fireEvent.click(await findLink(right, "src/beta.ts:42"));
  await shownSlot("/s/src/beta.ts");
  fireEvent.click(tabs(right)[0]);
  fireEvent.click(await findLink(right, "a.ts:3"));
  await shownSlot("/s/a.ts");
  await waitFor(() => expect(tabs(right)).toHaveLength(3));
  dirtyEditor("/s/src/beta.ts");

  fireEvent.click(screen.getByRole("button", { name: "Close pane 2" }));
  await screen.findByText("Save changes to beta.ts?");
  fireEvent.click(button(/^Don.t Save$/));
  await waitFor(() => expect(screen.queryByRole("region", { name: "Pane 2" })).toBeNull());
  expect(allTabsNamed(/beta\.ts/)).toHaveLength(0);
  expect(allTabsNamed(/^a\.ts/)).toHaveLength(1);
  expect(tabs(left)).toHaveLength(3);
});

test("a_dialog_in_a_hidden_tab_leaves_the_keys_working", async () => {
  const [pane] = await oneChat();
  await openBeta(pane);
  const beta = dirtyEditor(BETA);
  fireEvent.click(tabs(pane)[0]);
  const hiddenPanel = [...document.querySelectorAll<HTMLElement>('[role="tabpanel"]')].find(
    (p) => p.hidden,
  );
  if (!hiddenPanel) throw new Error("no hidden tab panel");
  const left = document.createElement("div");
  left.setAttribute("role", "dialog");
  left.setAttribute("aria-modal", "true");
  hiddenPanel.append(left);

  press("s", "KeyS", { metaKey: true, altKey: true });
  await waitFor(() => expect(beta.save).toHaveBeenCalledTimes(1));
  left.remove();
});

test("the_guard_saves_without_questions", async () => {
  await oneChat();
  const beta = dirtyEditor(BETA);
  await quitRequested();
  await screen.findByText("Save changes to beta.ts?");
  fireEvent.click(button("Save"));
  await waitFor(() => expect(beta.save).toHaveBeenCalledWith(true));
});
