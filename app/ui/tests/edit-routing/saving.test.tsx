import { act, cleanup, fireEvent, waitFor } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { actionFor } from "../../src/keyboard";
import { installMatchMedia, tauri } from "../theme/harness";
import {
  findLink,
  resetViewerApi,
  say,
  seed,
  settle,
  shownSlot,
  tabs,
  usePlatform,
} from "../viewer-routing/helpers";
import { resetApi } from "../workspace/helpers";
import { dirtyEditor, fakeEditor, forgetEditors } from "./editors";
import { ALPHA, BETA, ev, menu, press, resetEditorApi, resetSeen } from "./helpers";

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

const openBeta = async () => {
  const [pane] = await seed([{ tabs: ["chat:k1", "chat:k2"], active: "chat:k1" }], 0, [
    ["k1", "/r"],
    ["k2", "/s"],
  ]);
  say("k1", "Look at src/beta.ts:42 for the fake bug.");
  fireEvent.click(await findLink(pane, "src/beta.ts:42"));
  await shownSlot(BETA);
  await waitFor(() => expect(tabs(pane)[1]).toHaveAttribute("aria-selected", "true"));
  return pane;
};

const pastFoldWindow = () =>
  act(async () => {
    await new Promise((r) => setTimeout(r, 800));
  });

const altGraph = (init: KeyboardEventInit) => {
  const event = new KeyboardEvent("keydown", { bubbles: true, cancelable: true, ...init });
  Object.defineProperty(event, "getModifierState", {
    value: (key: string) => key === "AltGraph",
  });
  act(() => {
    document.body.dispatchEvent(event);
  });
};

test("save_from_key_and_menu_saves_once", async () => {
  expect(actionFor(ev("s", { metaKey: true }), "mac")).toBe("save");
  expect(actionFor(ev("s", { ctrlKey: true }), "other")).toBe("save");
  expect(actionFor(ev("s", {}), "mac")).toBeNull();

  await openBeta();
  const handle = dirtyEditor(BETA);
  press("s", "KeyS", { metaKey: true });
  await menu("save");
  await waitFor(() => expect(handle.save).toHaveBeenCalledTimes(1));
  await settle();
  expect(handle.save).toHaveBeenCalledTimes(1);
});

test("altgr_text_is_typed_not_saved", async () => {
  expect(actionFor(ev("s", { metaKey: true, altKey: true }), "mac")).toBe("saveAll");
  expect(actionFor(ev("s", { ctrlKey: true, altKey: true }), "other")).toBeNull();

  usePlatform(false);
  await openBeta();
  const beta = dirtyEditor(BETA);
  const alpha = dirtyEditor(ALPHA);

  altGraph({ key: "s", code: "KeyS", ctrlKey: true, altKey: true });
  await settle();
  press("s", "KeyS", { ctrlKey: true, altKey: true });
  await settle();
  expect(beta.save).not.toHaveBeenCalled();
  expect(alpha.save).not.toHaveBeenCalled();

  cleanup();
  usePlatform(true);
  await openBeta();
  altGraph({ key: "s", code: "KeyS", metaKey: true, altKey: true });
  await settle();
  expect(beta.save).not.toHaveBeenCalled();

  press("s", "KeyS", { metaKey: true, altKey: true });
  await waitFor(() => expect(beta.save).toHaveBeenCalledTimes(1));
  await waitFor(() => expect(alpha.save).toHaveBeenCalledTimes(1));
});

test("save_key_and_menu_save_the_focused_editor", async () => {
  const pane = await openBeta();
  const beta = fakeEditor(BETA);
  const other = fakeEditor(ALPHA);

  await menu("save");
  await waitFor(() => expect(beta.save).toHaveBeenCalledTimes(1));

  fireEvent.click(tabs(pane)[0]);
  await waitFor(() => expect(tabs(pane)[0]).toHaveAttribute("aria-selected", "true"));
  await pastFoldWindow();
  await menu("save");
  await settle();
  press("s", "KeyS", { metaKey: true });
  await settle();
  expect(beta.save).toHaveBeenCalledTimes(1);
  expect(other.save).not.toHaveBeenCalled();

  fireEvent.click(tabs(pane)[1]);
  await waitFor(() => expect(tabs(pane)[1]).toHaveAttribute("aria-selected", "true"));
  await pastFoldWindow();
  press("s", "KeyS", { metaKey: true });
  await waitFor(() => expect(beta.save).toHaveBeenCalledTimes(2));
  await settle();
  expect(beta.save).toHaveBeenCalledTimes(2);
  expect(other.save).not.toHaveBeenCalled();
});

test("save_all_saves_every_dirty_editor", async () => {
  await openBeta();
  const beta = dirtyEditor(BETA);
  const hidden = dirtyEditor("/r/hidden.ts");
  const clean = fakeEditor(ALPHA);

  press("s", "KeyS", { metaKey: true, altKey: true });
  await waitFor(() => expect(beta.save).toHaveBeenCalledTimes(1));
  await waitFor(() => expect(hidden.save).toHaveBeenCalledTimes(1));
  expect(clean.save).not.toHaveBeenCalled();

  await pastFoldWindow();
  await menu("saveAll");
  await waitFor(() => expect(beta.save).toHaveBeenCalledTimes(2));
  await waitFor(() => expect(hidden.save).toHaveBeenCalledTimes(2));
  expect(clean.save).not.toHaveBeenCalled();
});
