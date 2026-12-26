import { act, cleanup, fireEvent, screen, waitFor } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { type ClosedTab, closedCount, popClosed, pushClosed } from "../../src/workspace/closedTabs";
import { initialWorkspace, layoutOf, reduce, type WorkspaceState } from "../../src/workspace/store";
import { installMatchMedia, tauri } from "../theme/harness";
import { live, mocks, resetApi } from "../workspace/helpers";
import {
  allTabsNamed,
  findLink,
  LAYOUT_KEY,
  resetViewerApi,
  say,
  seed,
  settle,
  shownSlot,
  slots,
  tabs,
  turnEnd,
  usePlatform,
} from "./helpers";

vi.mock("@xterm/xterm", async () => (await import("../workspace/helpers")).xtermMock());
vi.mock("@xterm/addon-fit", async () => (await import("../workspace/helpers")).fitMock());
vi.mock("../../src/api", async () => (await import("../workspace/helpers")).createApiMock());
vi.mock("../../src/viewer/ViewerSlot", async () => (await import("./helpers")).viewerSlotMock());

await import("../../src/api");

vi.setConfig({ testTimeout: 15_000 });

const BETA = "/r/src/beta.ts";

beforeEach(() => {
  resetApi();
  resetViewerApi();
  localStorage.clear();
  tauri.setTheme.mockReset();
  tauri.setTheme.mockResolvedValue(undefined);
  installMatchMedia(false);
  usePlatform(false);
  while (closedCount() > 0) popClosed();
});

afterEach(() => {
  cleanup();
  vi.restoreAllMocks();
  localStorage.clear();
});

const openBeta = async () => {
  const [pane] = await seed([{ tabs: ["chat:k1", "chat:k2"], active: "chat:k1" }], 0, [
    ["k1", "/r"],
    ["k2", "/s"],
  ]);
  say("k1", "Look at src/beta.ts:42 for the fake bug.");
  fireEvent.click(await findLink(pane, "src/beta.ts:42"));
  await shownSlot(BETA);
  return pane;
};

const chatState = (): WorkspaceState => {
  const s = live("k1", "/r", "ready");
  return {
    ...initialWorkspace(),
    tabs: [{ id: "chat:k1", kind: "chat", key: "k1", title: "r", cwd: "/r" }],
    panes: [{ id: 1, tabs: ["chat:k1"], active: "chat:k1", error: null }],
    focus: 1,
    live: [s],
    chatSessions: { k1: s },
    nextPane: 2,
  } as unknown as WorkspaceState;
};

test("viewer_tabs_are_not_saved", async () => {
  const opened = reduce(chatState(), {
    type: "openViewer",
    path: "/r/a.ts",
    line: 3,
    mode: "file",
    cwd: "/r",
  });
  expect(opened.tabs).toContainEqual({
    id: "viewer:/r/a.ts",
    kind: "viewer",
    path: "/r/a.ts",
    title: "a.ts",
    line: 3,
    column: null,
    mode: "file",
    cwd: "/r",
  });
  expect(opened.panes[0].tabs).toEqual(["chat:k1", "viewer:/r/a.ts"]);
  expect(opened.panes[0].active).toBe("viewer:/r/a.ts");
  const layout = layoutOf(opened);
  expect(layout.panes[0].tabs).toEqual(["chat:k1"]);
  expect(JSON.stringify(layout)).not.toContain("viewer:");

  await openBeta();
  await settle();
  const saved = localStorage.getItem(LAYOUT_KEY) ?? "";
  expect(saved).toContain("chat:k1");
  expect(saved).not.toContain("viewer:");
});

test("closed_viewer_tab_reopens", async () => {
  const entry: ClosedTab = { kind: "viewer", path: "/r/x.ts", line: 9, mode: "diff", cwd: "/r" };
  pushClosed(entry);
  expect(popClosed()).toEqual(entry);

  const pane = await openBeta();
  fireEvent.click(screen.getByRole("button", { name: "Close beta.ts" }));
  await waitFor(() => expect(allTabsNamed(/beta\.ts/)).toHaveLength(0));
  expect(slots(BETA)).toHaveLength(0);

  act(() => {
    fireEvent.keyDown(document.body, { key: "T", code: "KeyT", ctrlKey: true, shiftKey: true });
  });
  const slot = await shownSlot(BETA);
  expect(slot.dataset.line).toBe("42");
  expect(slot.dataset.mode).toBe("file");
  expect(slot.dataset.cwd).toBe("/r");
  expect(allTabsNamed(/beta\.ts/)).toHaveLength(1);
  expect(tabs(pane)).toHaveLength(3);
});

test("turn_end_bumps_the_epoch", async () => {
  await openBeta();
  expect((await shownSlot(BETA)).dataset.epoch).toBe("0");

  turnEnd("k2");
  await settle();
  expect((await shownSlot(BETA)).dataset.epoch).toBe("0");

  turnEnd("k1");
  await waitFor(() => expect(slots(BETA)[0]?.dataset.epoch).toBe("1"));
  expect(mocks.viewerOpen).toHaveBeenCalledTimes(1);
});
