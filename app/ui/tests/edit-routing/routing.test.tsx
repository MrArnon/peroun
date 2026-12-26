import { act, cleanup, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { closedCount, popClosed } from "../../src/workspace/closedTabs";
import {
  initialWorkspace,
  layoutOf,
  reduce,
  type ViewerTab,
  viewerTabId,
  type WorkspaceState,
} from "../../src/workspace/store";
import { installMatchMedia, tauri } from "../theme/harness";
import {
  allTabsNamed,
  findLink,
  LAYOUT_KEY,
  push,
  resetViewerApi,
  say,
  seed,
  settle,
  shownSlot,
  slots,
  tabs,
  tabTexts,
  turnEnd,
  usePlatform,
} from "../viewer-routing/helpers";
import { live, resetApi } from "../workspace/helpers";
import { forgetEditors } from "./editors";
import {
  BETA,
  press,
  resetEditorApi,
  resetSeen,
  seen,
  showFiles,
  showSearch,
  viewerProps,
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

const twoChats = () =>
  seed([{ tabs: ["chat:k1", "chat:k2"], active: "chat:k1" }], 0, [
    ["k1", "/r"],
    ["k2", "/s"],
  ]);

const fromTree = async (path: string, options: Record<string, unknown>) => {
  await showFiles();
  await act(async () => {
    seen.explorer?.openFile(path, options);
  });
};

const sayBeta = async (pane: HTMLElement) => {
  say("k1", "Look at src/beta.ts:42 for the fake bug.");
  await findLink(pane, "src/beta.ts:42");
};

const clickBetaLink = async (pane: HTMLElement) => {
  fireEvent.click(tabs(pane)[0]);
  const links = await within(pane).findAllByRole("link", { name: "src/beta.ts:42" });
  fireEvent.click(links[0]);
};

const selectedIndex = (pane: HTMLElement) =>
  tabs(pane).findIndex((t) => t.getAttribute("aria-selected") === "true");

test("tree_quick_open_and_search_open_for_editing", async () => {
  const [pane] = await twoChats();

  await fromTree("/r/tree.ts", { edit: true, line: 4, column: 2 });
  await waitFor(() => expect(tabs(pane)).toHaveLength(3));
  expect(tabTexts(pane)[1]).toMatch(/tree\.ts/);
  await waitFor(() => expect(selectedIndex(pane)).toBe(1));
  const tree = await shownSlot("/r/tree.ts");
  expect(tree.dataset.mode).toBe("edit");
  expect(tree.dataset.line).toBe("4");
  expect(tree.dataset.column).toBe("2");

  await showSearch();
  await act(async () => {
    seen.search?.openFile("/r/found.ts", { edit: true, line: 9, column: 3 });
  });
  await waitFor(() => expect(tabs(pane)).toHaveLength(4));
  expect(tabTexts(pane)[2]).toMatch(/found\.ts/);
  const found = await shownSlot("/r/found.ts");
  expect(found.dataset.mode).toBe("edit");
  expect(found.dataset.line).toBe("9");
  expect(found.dataset.column).toBe("3");

  press("p", "KeyP", { metaKey: true });
  await waitFor(() => expect(seen.quickOpen?.open).toBe(true));
  await act(async () => {
    seen.quickOpen?.openFile("/r/quick.ts", { edit: true, line: 1 });
    seen.quickOpen?.onClose();
  });
  await waitFor(() => expect(tabs(pane)).toHaveLength(5));
  expect(tabTexts(pane)[3]).toMatch(/quick\.ts/);
  const quick = await shownSlot("/r/quick.ts");
  expect(quick.dataset.mode).toBe("edit");
  expect(quick.dataset.line).toBe("1");
});

test("side_opens_in_the_next_pane", async () => {
  const [left] = await seed([{ tabs: ["chat:k1"], active: "chat:k1" }], 0, [["k1", "/r"]]);

  await fromTree("/r/side.ts", { edit: true, line: 3, side: true });
  const right = await screen.findByRole("region", { name: "Pane 2" });
  await waitFor(() => expect(tabTexts(right).some((t) => /side\.ts/.test(t))).toBe(true));
  expect(tabs(left)).toHaveLength(1);
  const side = await shownSlot("/r/side.ts");
  expect(side.dataset.mode).toBe("edit");
  expect(side.dataset.line).toBe("3");

  fireEvent.click(tabs(left)[0]);
  await act(async () => {
    seen.explorer?.openFile("/r/other.ts", { edit: true, side: true });
  });
  await waitFor(() => expect(tabTexts(right).some((t) => /other\.ts/.test(t))).toBe(true));
  expect(screen.getAllByRole("region", { name: /^Pane \d$/ })).toHaveLength(2);
  expect(tabs(left)).toHaveLength(1);
});

test("chat_links_still_open_the_viewer", async () => {
  const [pane] = await seed([{ tabs: ["chat:k1"], active: "chat:k1" }], 0, [["k1", "/r"]]);
  await sayBeta(pane);
  await clickBetaLink(pane);
  const viewer = await shownSlot(BETA);
  expect(viewer.dataset.mode).toBe("file");
  expect(viewer.dataset.line).toBe("42");

  await fromTree(BETA, { edit: true, line: 5 });
  await waitFor(() => expect(slots(BETA)[0]?.dataset.mode).toBe("edit"));
  expect(slots(BETA)[0].dataset.line).toBe("5");
  expect(allTabsNamed(/beta\.ts/)).toHaveLength(1);

  await clickBetaLink(pane);
  await waitFor(() => expect(slots(BETA)[0]?.dataset.line).toBe("42"));
  expect(slots(BETA)[0].dataset.mode).toBe("edit");
  expect(allTabsNamed(/beta\.ts/)).toHaveLength(1);
  await waitFor(() => expect(allTabsNamed(/beta\.ts/)[0]).toHaveAttribute("aria-selected", "true"));
});

test("one_tab_per_file_keeps_edit_mode", async () => {
  await twoChats();
  await fromTree(BETA, { edit: true, line: 4 });
  await shownSlot(BETA);

  await act(async () => {
    seen.explorer?.openFile(BETA, { edit: true, line: 9 });
  });
  await waitFor(() => expect(slots(BETA)[0]?.dataset.line).toBe("9"));
  expect(slots(BETA)[0].dataset.mode).toBe("edit");
  expect(allTabsNamed(/beta\.ts/)).toHaveLength(1);

  await act(async () => {
    viewerProps(BETA).openFile(BETA, { line: 12 });
  });
  await waitFor(() => expect(slots(BETA)[0]?.dataset.line).toBe("12"));
  expect(slots(BETA)[0].dataset.mode).toBe("edit");
  expect(allTabsNamed(/beta\.ts/)).toHaveLength(1);
  expect(slots(BETA)).toHaveLength(1);
});

test("agent_busy_follows_live_turns", async () => {
  const [pane] = await twoChats();
  await sayBeta(pane);
  await clickBetaLink(pane);
  expect((await shownSlot(BETA)).dataset.agentBusy).toBe("false");

  push("k2", { kind: "userPrompt", text: "fake work elsewhere" });
  await settle();
  expect(slots(BETA)[0].dataset.agentBusy).toBe("false");
  turnEnd("k2");

  push("k1", { kind: "userPrompt", text: "fake work here" });
  await waitFor(() => expect(slots(BETA)[0]?.dataset.agentBusy).toBe("true"));
  turnEnd("k1");
  await waitFor(() => expect(slots(BETA)[0]?.dataset.agentBusy).toBe("false"));
});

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

const viewerOf = (s: WorkspaceState, path: string) =>
  s.tabs.find((t) => t.id === viewerTabId(path)) as ViewerTab;

test("edit_tabs_are_not_saved_across_restart", async () => {
  const opened = reduce(chatState(), {
    type: "openViewer",
    path: "/r/a.ts",
    line: 3,
    mode: "file",
    cwd: "/r",
  });
  expect(viewerOf(opened, "/r/a.ts").column).toBeNull();
  const tabId = viewerTabId("/r/a.ts");
  const editing = reduce(opened, { type: "setViewerMode", tabId, mode: "edit", line: 7 });
  expect(viewerOf(editing, "/r/a.ts")).toMatchObject({ mode: "edit", line: 7, column: null });
  const kept = reduce(editing, { type: "setViewerMode", tabId, mode: "diff" });
  expect(viewerOf(kept, "/r/a.ts")).toMatchObject({ mode: "diff", line: 7 });
  expect(JSON.stringify(layoutOf(editing))).not.toContain("viewer:");

  const [pane] = await twoChats();
  await fromTree(BETA, { edit: true, line: 4 });
  await shownSlot(BETA);
  expect(tabs(pane)).toHaveLength(3);
  await settle();
  const saved = localStorage.getItem(LAYOUT_KEY) ?? "";
  expect(saved).toContain("chat:k1");
  expect(saved).not.toContain("viewer:");

  cleanup();
  resetSeen();
  const App = (await import("../../src/App")).default;
  render(<App />);
  const again = await screen.findByRole("region", { name: "Pane 1" });
  await waitFor(() => expect(tabs(again)).toHaveLength(2));
  await settle();
  expect(slots(BETA)).toHaveLength(0);
  expect(allTabsNamed(/beta\.ts/)).toHaveLength(0);
});

test("closed_edit_tab_reopens_in_edit_mode", async () => {
  const [pane] = await twoChats();
  await fromTree(BETA, { edit: true, line: 4, column: 2 });
  expect((await shownSlot(BETA)).dataset.mode).toBe("edit");

  fireEvent.click(screen.getByRole("button", { name: "Close beta.ts" }));
  await waitFor(() => expect(allTabsNamed(/beta\.ts/)).toHaveLength(0));
  expect(screen.queryByText(/unsaved changes|Save changes to/)).toBeNull();

  press("T", "KeyT", { metaKey: true, shiftKey: true });
  const slot = await shownSlot(BETA);
  expect(slot.dataset.mode).toBe("edit");
  expect(slot.dataset.line).toBe("4");
  expect(allTabsNamed(/beta\.ts/)).toHaveLength(1);
  expect(tabs(pane)).toHaveLength(3);
});
