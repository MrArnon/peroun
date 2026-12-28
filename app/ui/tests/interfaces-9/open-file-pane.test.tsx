import { act, cleanup, screen, waitFor } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { closedCount, popClosed } from "../../src/workspace/closedTabs";
import { forgetEditors } from "../edit-routing/editors";
import { resetEditorApi, resetSeen, seen, showFiles } from "../edit-routing/helpers";
import { installMatchMedia, tauri } from "../theme/harness";
import { resetViewerApi, seed, shownSlot, tabTexts, usePlatform } from "../viewer-routing/helpers";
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

const open = async (path: string, options: Record<string, unknown>) => {
  await showFiles();
  await act(async () => {
    seen.explorer?.openFile(path, options);
  });
};

const has = (pane: HTMLElement, name: RegExp) => tabTexts(pane).some((t) => name.test(t));

// Panes restored from a saved layout are numbered from 1 in their saved order.
test("open_file_takes_a_pane", async () => {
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

  await open("/r/unknown-pane.ts", { edit: true, pane: 999 });
  await waitFor(() => expect(has(left, /unknown-pane\.ts/)).toBe(true));
  expect(has(right, /unknown-pane\.ts/), "an unknown pane opens in the focused one").toBe(false);
  await shownSlot("/r/unknown-pane.ts");

  await open("/r/second.ts", { edit: true, line: 2, pane: 2 });
  await waitFor(() => expect(has(right, /second\.ts/)).toBe(true));
  expect(has(left, /second\.ts/)).toBe(false);
  const second = await shownSlot("/r/second.ts");
  expect(second.dataset.line).toBe("2");
  expect(screen.getAllByRole("region", { name: /^Pane \d$/ })).toHaveLength(2);

  await open("/r/then.ts", { edit: true });
  await waitFor(() =>
    expect(has(right, /then\.ts/), "the pane it opened in is focused").toBe(true),
  );
  expect(has(left, /then\.ts/)).toBe(false);

  await open("/r/first.ts", { edit: true, pane: 1 });
  await waitFor(() => expect(has(left, /first\.ts/)).toBe(true));
  expect(has(right, /first\.ts/)).toBe(false);
});
