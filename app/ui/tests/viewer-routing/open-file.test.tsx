import { act, cleanup, fireEvent, screen, waitFor } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { actionFor } from "../../src/keyboard";
import { installMatchMedia, tauri } from "../theme/harness";
import { mocks, resetApi } from "../workspace/helpers";
import {
  fakeFile,
  resetViewerApi,
  seed,
  settle,
  shownSlot,
  slots,
  tabs,
  tabTexts,
  usePlatform,
} from "./helpers";

vi.mock("@xterm/xterm", async () => (await import("../workspace/helpers")).xtermMock());
vi.mock("@xterm/addon-fit", async () => (await import("../workspace/helpers")).fitMock());
vi.mock("../../src/api", async () => (await import("../workspace/helpers")).createApiMock());
vi.mock("../../src/viewer/ViewerSlot", async () => (await import("./helpers")).viewerSlotMock());

await import("../../src/api");

vi.setConfig({ testTimeout: 15_000 });

const PICKED = "/r/picked.ts";

beforeEach(() => {
  resetApi();
  resetViewerApi();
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
});

const twoPanes = () =>
  seed(
    [
      { tabs: ["chat:k1"], active: "chat:k1" },
      { tabs: ["chat:k2", "chat:k3"], active: "chat:k2" },
    ],
    1,
    [
      ["k1", "/q"],
      ["k2", "/r"],
      ["k3", "/s"],
    ],
  );

const commandO = () =>
  act(() => {
    fireEvent.keyDown(document.body, { key: "o", code: "KeyO", metaKey: true });
  });

const key = (k: string, mods: { metaKey?: boolean; ctrlKey?: boolean }) => ({
  key: k,
  metaKey: false,
  ctrlKey: false,
  shiftKey: false,
  altKey: false,
  ...mods,
});

test("open_file_uses_the_core_dialog", async () => {
  expect(actionFor(key("o", { metaKey: true }), "mac")).toBe("openFile");
  expect(actionFor(key("o", { ctrlKey: true }), "other")).toBe("openFile");
  expect(actionFor(key("o", {}), "mac")).toBeNull();

  mocks.viewerPick.mockResolvedValue(fakeFile(PICKED, { id: "fake-pick-1" }));
  const [left, right] = await twoPanes();
  await commandO();

  await waitFor(() => expect(mocks.viewerPick).toHaveBeenCalledTimes(1));
  await waitFor(() => expect(tabs(right)).toHaveLength(3));
  expect(tabTexts(right)[2]).toMatch(/picked\.ts/);
  await waitFor(() => expect(tabs(right)[2]).toHaveAttribute("aria-selected", "true"));
  expect(tabs(left)).toHaveLength(1);
  const slot = await shownSlot(PICKED);
  expect(slot.dataset.mode).toBe("file");
  await waitFor(() => expect(mocks.viewerClose).toHaveBeenCalledWith("fake-pick-1"));
  expect(mocks.viewerOpenDefault).not.toHaveBeenCalled();
});

test("cancelled_dialog_opens_nothing", async () => {
  mocks.viewerPick.mockResolvedValue(null);
  const [left, right] = await twoPanes();
  const alerts = screen.queryAllByRole("alert").length;
  await commandO();

  await waitFor(() => expect(mocks.viewerPick).toHaveBeenCalledTimes(1));
  await settle();
  expect(tabs(left)).toHaveLength(1);
  expect(tabs(right)).toHaveLength(2);
  expect(slots(PICKED)).toHaveLength(0);
  expect(screen.queryAllByTestId("fake-viewer-slot")).toHaveLength(0);
  expect(screen.queryAllByRole("alert")).toHaveLength(alerts);
  expect(mocks.viewerClose).not.toHaveBeenCalled();
  expect(mocks.viewerOpenDefault).not.toHaveBeenCalled();
});
