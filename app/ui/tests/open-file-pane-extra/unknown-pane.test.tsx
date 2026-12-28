import { act, cleanup, fireEvent, waitFor, within } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { closedCount, popClosed } from "../../src/workspace/closedTabs";
import { forgetEditors } from "../edit-routing/editors";
import { resetEditorApi, resetSeen, seen, showFiles } from "../edit-routing/helpers";
import { installMatchMedia, tauri } from "../theme/harness";
import { resetViewerApi, seed, tabTexts, usePlatform } from "../viewer-routing/helpers";
import { resetApi } from "../workspace/helpers";

vi.mock("@xterm/xterm", async () => (await import("../workspace/helpers")).xtermMock());
vi.mock("@xterm/addon-fit", async () => (await import("../workspace/helpers")).fitMock());
vi.mock("../../src/api", async () => (await import("../edit-routing/helpers")).createEditApiMock());
vi.mock("@tauri-apps/api/core", async (original) => ({
  ...(await original<object>()),
  invoke: vi.fn().mockResolvedValue(undefined),
}));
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
  while (closedCount() > 0) popClosed();
});

afterEach(() => {
  cleanup();
  vi.restoreAllMocks();
  localStorage.clear();
  forgetEditors();
});

const has = (pane: HTMLElement, name: RegExp) => tabTexts(pane).some((t) => name.test(t));

test("unknown_pane_opens_in_the_focused_pane_not_the_source_tabs", async () => {
  const [left, right] = (await seed(
    [
      { tabs: ["chat:k1"], active: "chat:k1" },
      { tabs: ["chat:k2"], active: "chat:k2" },
    ],
    0,
    [
      ["k1", "/r"],
      ["k2", "/s"],
    ],
  )) as [HTMLElement, HTMLElement];

  await showFiles();
  await act(async () => {
    seen.explorer?.openFile("/r/source.ts", { edit: true, pane: 2 });
  });
  await waitFor(() => expect(has(right, /source\.ts/)).toBe(true));
  await waitFor(() => expect(seen.viewers.get("/r/source.ts")).toBeDefined());

  fireEvent.click(within(left).getAllByRole("tab")[0] as HTMLElement);
  await act(async () => {
    seen.viewers.get("/r/source.ts")?.openFile("/r/target.ts", { edit: true, pane: 999 });
  });
  await waitFor(() => expect(has(left, /target\.ts/)).toBe(true));
  expect(has(right, /target\.ts/)).toBe(false);
});
