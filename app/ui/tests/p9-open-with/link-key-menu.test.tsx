import { act, cleanup, fireEvent, waitFor, within } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { installMatchMedia, tauri } from "../theme/harness";
import { findLink, resetViewerApi, say, seed, settle } from "../viewer-routing/helpers";
import { mocks, resetApi } from "../workspace/helpers";
import { OPENED, onPlatform, openMenu } from "./helpers";

const touched = vi.hoisted(() => ({ touchedFiles: vi.fn() }));

vi.mock("@xterm/xterm", async () => (await import("../workspace/helpers")).xtermMock());
vi.mock("@xterm/addon-fit", async () => (await import("../workspace/helpers")).fitMock());
vi.mock("../../src/api", async () => (await import("../workspace/helpers")).createApiMock());
vi.mock("../../src/viewer/ViewerSlot", async () =>
  (await import("../viewer-routing/helpers")).viewerSlotMock(),
);
vi.mock("../../src/changes/touched", () => touched);

await import("../../src/api");

vi.setConfig({ testTimeout: 15_000 });

const LINK = "src/beta.ts:42";

beforeEach(async () => {
  resetApi();
  resetViewerApi();
  mocks.openWithPick = vi.fn().mockResolvedValue(OPENED);
  localStorage.clear();
  tauri.setTheme.mockReset();
  tauri.setTheme.mockResolvedValue(undefined);
  installMatchMedia(false);
  const { touchedMock } = await import("../viewer-routing/helpers");
  touched.touchedFiles.mockReset().mockImplementation(touchedMock().touchedFiles);
  onPlatform("mac");
});

afterEach(() => {
  cleanup();
  vi.restoreAllMocks();
  localStorage.clear();
});

test("the contextmenu event after the menu key opens no second menu", async () => {
  const [pane] = await seed([{ tabs: ["chat:k1"], active: "chat:k1" }], 0, [["k1", "/r"]]);
  say("k1", "Look at src/beta.ts:42 for the fake bug.");
  const link = await findLink(pane, LINK);
  act(() => link.focus());

  fireEvent.keyDown(link, { key: "ContextMenu" });
  const menu = await openMenu("File");
  await waitFor(() =>
    expect(within(menu).getAllByRole("menuitem")).toContain(document.activeElement),
  );
  const item = document.activeElement;
  fireEvent.contextMenu(link);
  await settle();
  expect(menu).toBeInTheDocument();
  expect(document.activeElement).toBe(item);
});
