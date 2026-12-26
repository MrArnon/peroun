import { act, cleanup, fireEvent, screen, waitFor, within } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import {
  domId,
  initialWorkspace,
  reduce,
  type ViewerTab,
  viewerEpoch,
  viewerTabId,
} from "../../src/workspace/store";
import { installMatchMedia, tauri } from "../theme/harness";
import { mocks, resetApi } from "../workspace/helpers";
import { fakeFile, resetViewerApi, seed, shownSlot, tabs, usePlatform } from "./helpers";

const touched = vi.hoisted(() => ({ touchedFiles: vi.fn() }));

vi.mock("@xterm/xterm", async () => (await import("../workspace/helpers")).xtermMock());
vi.mock("@xterm/addon-fit", async () => (await import("../workspace/helpers")).fitMock());
vi.mock("../../src/api", async () => (await import("../workspace/helpers")).createApiMock());
vi.mock("../../src/viewer/ViewerSlot", async () => (await import("./helpers")).viewerSlotMock());
vi.mock("../../src/changes/touched", () => touched);

await import("../../src/api");

vi.setConfig({ testTimeout: 15_000 });

const SPACED = "/r/My Docs/a.ts";

beforeEach(async () => {
  resetApi();
  resetViewerApi();
  localStorage.clear();
  tauri.setTheme.mockReset();
  tauri.setTheme.mockResolvedValue(undefined);
  installMatchMedia(false);
  const { touchedMock } = await import("./helpers");
  touched.touchedFiles.mockReset().mockImplementation(touchedMock().touchedFiles);
  usePlatform(true);
});

afterEach(() => {
  cleanup();
  vi.restoreAllMocks();
  localStorage.clear();
});

test("a_path_with_spaces_keeps_the_tab_and_panel_linked", async () => {
  mocks.viewerPick.mockResolvedValue(fakeFile(SPACED, { id: "fake-pick-1" }));
  const [pane] = await seed([{ tabs: ["chat:k1"], active: "chat:k1" }], 0, [["k1", "/r"]]);
  act(() => {
    fireEvent.keyDown(document.body, { key: "o", code: "KeyO", metaKey: true });
  });
  await waitFor(() => expect(tabs(pane)).toHaveLength(2));
  await shownSlot(SPACED);

  const tab = tabs(pane)[1];
  expect(tab.id).not.toMatch(/\s/);
  const panel = document.getElementById(tab.getAttribute("aria-controls") ?? "");
  expect(panel).not.toBeNull();
  expect(panel?.getAttribute("aria-labelledby")).toBe(tab.id);
  expect(within(pane).getByRole("tabpanel", { name: /a\.ts/ })).toBe(panel);
});

test("dom_ids_keep_ids_without_spaces_and_stay_distinct", () => {
  expect(domId("chat:s-2")).toBe("chat:s-2");
  const ids = ["viewer:/r/a b", "viewer:/r/a%0020b", "viewer:/r/a\tb", "viewer:/r/a_b"];
  const dom = ids.map(domId);
  expect(new Set(dom).size).toBe(ids.length);
  for (const d of dom) expect(d).not.toMatch(/\s/);
});

const viewerIn = (path: string, cwd: string) => {
  const s = reduce(initialWorkspace(), { type: "openViewer", path, cwd });
  return { s, tab: s.tabs.find((t) => t.id === viewerTabId(path)) as ViewerTab };
};

test("turn_end_matches_a_folder_with_a_trailing_separator", () => {
  const { s, tab } = viewerIn("/r/sub/a.ts", "/q");
  expect(viewerEpoch(reduce(s, { type: "turnEnded", cwd: "/r/" }), tab)).toBe(1);
  expect(viewerEpoch(reduce(s, { type: "turnEnded", cwd: "/" }), tab)).toBe(1);
  expect(viewerEpoch(reduce(s, { type: "turnEnded", cwd: "/rs/" }), tab)).toBe(0);
});

test("turn_end_matches_windows_folders_regardless_of_case", () => {
  const { s, tab } = viewerIn("C:\\Work\\Repo\\a.ts", "D:\\other");
  expect(viewerEpoch(reduce(s, { type: "turnEnded", cwd: "c:\\work\\repo" }), tab)).toBe(1);
  expect(viewerEpoch(reduce(s, { type: "turnEnded", cwd: "C:\\" }), tab)).toBe(1);
  expect(viewerEpoch(reduce(s, { type: "turnEnded", cwd: "C:\\Work\\Rep" }), tab)).toBe(0);
});

test("opening_from_changes_clears_an_earlier_error", async () => {
  const [pane] = await seed([{ tabs: ["chat:k1"], active: "chat:k1" }], 0, [["k1", "/r"]]);
  fireEvent.click(await within(pane).findByRole("button", { name: /^Changes, 1 file/ }));
  await waitFor(() => expect(tabs(pane)).toHaveLength(2));
  const open = await within(pane).findByRole("button", { name: "Open" }, { timeout: 3000 });

  mocks.resolvePath.mockResolvedValueOnce(null);
  fireEvent.click(open);
  await within(pane).findByRole("alert");

  fireEvent.click(open);
  await waitFor(() => expect(tabs(pane)).toHaveLength(3));
  await waitFor(() => expect(screen.queryByText(/not in this folder any more/)).toBeNull());
});
