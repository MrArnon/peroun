import { cleanup, fireEvent, waitFor, within } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { installMatchMedia, tauri } from "../theme/harness";
import { mocks, resetApi } from "../workspace/helpers";
import { resetViewerApi, seed, shownSlot, tabs, tabTexts, usePlatform } from "./helpers";

const touched = vi.hoisted(() => ({ touchedFiles: vi.fn() }));

vi.mock("@xterm/xterm", async () => (await import("../workspace/helpers")).xtermMock());
vi.mock("@xterm/addon-fit", async () => (await import("../workspace/helpers")).fitMock());
vi.mock("../../src/api", async () => (await import("../workspace/helpers")).createApiMock());
vi.mock("../../src/viewer/ViewerSlot", async () => (await import("./helpers")).viewerSlotMock());
vi.mock("../../src/changes/touched", () => touched);

await import("../../src/api");

vi.setConfig({ testTimeout: 15_000 });

beforeEach(async () => {
  resetApi();
  resetViewerApi();
  localStorage.clear();
  tauri.setTheme.mockReset();
  tauri.setTheme.mockResolvedValue(undefined);
  installMatchMedia(false);
  const { touchedMock } = await import("./helpers");
  touched.touchedFiles.mockReset().mockImplementation(touchedMock().touchedFiles);
  usePlatform(false);
});

afterEach(() => {
  cleanup();
  vi.restoreAllMocks();
  localStorage.clear();
});

test("changes_open_shows_the_diff", async () => {
  const [pane] = await seed([{ tabs: ["chat:k1"], active: "chat:k1" }], 0, [["k1", "/r"]]);
  fireEvent.click(await within(pane).findByRole("button", { name: /^Changes, 1 file/ }));
  await waitFor(() => expect(tabs(pane)).toHaveLength(2));

  fireEvent.click(await within(pane).findByRole("button", { name: "Open" }, { timeout: 3000 }));
  await waitFor(() => expect(mocks.viewerOpen).toHaveBeenCalledWith("/r/a.ts"));
  await waitFor(() => expect(tabs(pane)).toHaveLength(3));
  expect(tabTexts(pane)[1]).toMatch(/Changes/);
  expect(tabTexts(pane)[2]).toMatch(/(^|\s)a\.ts/);
  await waitFor(() => expect(tabs(pane)[2]).toHaveAttribute("aria-selected", "true"));

  const slot = await shownSlot("/r/a.ts");
  expect(slot.dataset.mode).toBe("diff");
  expect(slot.dataset.cwd).toBe("/r");
  expect(mocks.openPath).not.toHaveBeenCalled();
  await waitFor(() => expect(mocks.viewerClose).toHaveBeenCalledWith("fake-probe-1"));
});
