import { act, cleanup, fireEvent, screen, waitFor } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { actionFor } from "../../src/keyboard";
import { installMatchMedia, tauri } from "../theme/harness";
import { resetViewerApi, seed, shownSlot, tabs, usePlatform } from "../viewer-routing/helpers";
import { mocks, resetApi } from "../workspace/helpers";
import { forgetEditors } from "./editors";
import { ev, press, resetEditorApi, resetSeen, seen, showFiles, showSearch } from "./helpers";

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

const ALPHA_DIR = "/r/alpha";
const BETA_DIR = "/r/beta";

const twoChats = () =>
  seed([{ tabs: ["chat:k1", "chat:k2"], active: "chat:k1" }], 0, [
    ["k1", ALPHA_DIR],
    ["k2", BETA_DIR],
  ]);

test("quick_open_key_opens_the_dialog", async () => {
  expect(actionFor(ev("p", { metaKey: true }), "mac")).toBe("quickOpen");
  expect(actionFor(ev("p", { ctrlKey: true }), "other")).toBe("quickOpen");
  expect(actionFor(ev("p", {}), "other")).toBeNull();

  await twoChats();
  await waitFor(() => expect(seen.quickOpen).not.toBeNull());
  expect(seen.quickOpen?.open).toBe(false);
  expect(screen.queryByTestId("fake-quick-open")).toBeNull();

  press("p", "KeyP", { metaKey: true });
  expect(await screen.findByTestId("fake-quick-open")).toBeInTheDocument();
  expect(seen.quickOpen?.open).toBe(true);
  expect(seen.quickOpen?.folder).toBe(ALPHA_DIR);
  expect(seen.quickOpen?.recent).toEqual([]);

  const picked = `${ALPHA_DIR}/src/picked.ts`;
  await act(async () => {
    seen.quickOpen?.openFile(picked, { edit: true });
    seen.quickOpen?.onClose();
  });
  await waitFor(() => expect(screen.queryByTestId("fake-quick-open")).toBeNull());
  expect((await shownSlot(picked)).dataset.mode).toBe("edit");

  press("p", "KeyP", { metaKey: true });
  await screen.findByTestId("fake-quick-open");
  expect(seen.quickOpen?.recent).toEqual([picked]);

  await act(async () => seen.quickOpen?.onClose());
  cleanup();
  resetSeen();
  usePlatform(false);
  await twoChats();
  press("p", "KeyP", { ctrlKey: true });
  await screen.findByTestId("fake-quick-open");
  expect(seen.quickOpen?.folder).toBe(ALPHA_DIR);
});

test("files_and_search_keys_open_their_views", async () => {
  expect(actionFor(ev("E", { metaKey: true, shiftKey: true }), "mac")).toBe("showFiles");
  expect(actionFor(ev("E", { ctrlKey: true, shiftKey: true }), "other")).toBe("showFiles");
  expect(actionFor(ev("F", { metaKey: true, shiftKey: true }), "mac")).toBe("showSearch");
  expect(actionFor(ev("F", { ctrlKey: true, shiftKey: true }), "other")).toBe("showSearch");

  await twoChats();
  expect(screen.queryByTestId("fake-explorer")).toBeNull();

  press("E", "KeyE", { metaKey: true, shiftKey: true });
  await waitFor(() => expect(seen.explorer?.visible).toBe(true));
  expect(screen.getByTestId("fake-explorer")).toBeInTheDocument();

  press("F", "KeyF", { metaKey: true, shiftKey: true });
  await waitFor(() => expect(seen.search?.visible).toBe(true));
  await waitFor(() => expect(seen.explorer?.visible).toBe(false));

  press("E", "KeyE", { metaKey: true, shiftKey: true });
  await waitFor(() => expect(seen.explorer?.visible).toBe(true));
  await waitFor(() => expect(seen.search?.visible).toBe(false));
});

test("focused_folder_feeds_the_views", async () => {
  mocks.knownRepos.mockResolvedValue([ALPHA_DIR, "/r/gamma"]);
  const [pane] = await twoChats();

  await showFiles();
  await waitFor(() => expect(seen.explorer?.folder).toBe(ALPHA_DIR));
  await waitFor(() =>
    expect([...(seen.explorer?.folders ?? [])].sort()).toEqual([ALPHA_DIR, BETA_DIR, "/r/gamma"]),
  );

  fireEvent.click(tabs(pane)[1]);
  await waitFor(() => expect(seen.explorer?.folder).toBe(BETA_DIR));

  await showSearch();
  await waitFor(() => expect(seen.search?.folder).toBe(BETA_DIR));

  fireEvent.click(tabs(pane)[0]);
  await waitFor(() => expect(seen.search?.folder).toBe(ALPHA_DIR));
  expect(seen.explorer?.folder).toBe(ALPHA_DIR);
});
