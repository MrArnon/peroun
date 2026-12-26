import { act, cleanup, fireEvent, screen, waitFor, within } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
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
  dialogText,
  press,
  quitRequested,
  resetEditorApi,
  resetSeen,
  seen,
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

const ASK_BETA = "Save changes to beta.ts?";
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

test("a_save_in_flight_takes_no_second_click_and_a_cancel_drops_its_answer", async () => {
  const [pane] = await oneChat();
  await openBeta(pane);
  const beta = dirtyEditor(BETA);
  let answer: (ok: boolean) => void = () => {};
  beta.save.mockReturnValue(
    new Promise<boolean>((resolve) => {
      answer = resolve;
    }),
  );

  press("w", "KeyW", { metaKey: true });
  await screen.findByText(ASK_BETA);
  fireEvent.click(button("Save"));
  await waitFor(() => expect(button("Save")).toBeDisabled());
  expect(button(/^Don.t Save$/)).toBeDisabled();
  fireEvent.click(button("Save"));
  expect(beta.save).toHaveBeenCalledTimes(1);

  fireEvent.click(button("Cancel"));
  await waitFor(() => expect(screen.queryByText(ASK_BETA)).toBeNull());
  await act(async () => answer(true));
  await settle();
  expect(allTabsNamed(/beta\.ts/)).toHaveLength(1);
});

test("the_blocked_text_describes_the_dialog", async () => {
  await oneChat();
  dirtyEditor(ALPHA);
  dirtyEditor(BETA, { saves: false, blocked: MIXED });
  await quitRequested();
  await screen.findByText(dialogText(2));
  fireEvent.click(button("Save All"));
  const dialog = await screen.findByRole("alertdialog", { description: MIXED });
  expect(dialog).toHaveAccessibleName(dialogText(2));
  expect(within(dialog).getByRole("button", { name: "Save All" })).toBeEnabled();
  expect(mocks.editorExit).not.toHaveBeenCalled();
});

test("quick_open_keeps_the_last_twenty_files", async () => {
  await oneChat();
  await waitFor(() => expect(seen.quickOpen).not.toBeNull());
  for (let i = 0; i < 25; i++) act(() => seen.quickOpen?.openFile(`/r/f${i}.ts`));
  await waitFor(() => expect(seen.quickOpen?.recent).toHaveLength(20));
  expect(seen.quickOpen?.recent[0]).toBe("/r/f24.ts");
  expect(seen.quickOpen?.recent[19]).toBe("/r/f5.ts");
});
