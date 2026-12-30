import { act, cleanup, fireEvent, screen, waitFor, within } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { installMatchMedia, tauri } from "../theme/harness";
import { findLink, resetViewerApi, say, seed, settle, tabs } from "../viewer-routing/helpers";
import { mocks, resetApi } from "../workspace/helpers";
import { callOrder, choiceNames, OPEN_WITH, OPENED, onPlatform, openMenu } from "./helpers";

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

const BETA = "/r/src/beta.ts";
const LINK = "src/beta.ts:42";
// The copy choice shows the path it copies.
const ALL = [
  "Open in Peroun",
  "Open in the default app",
  OPEN_WITH,
  "Show in folder",
  `Copy path ${BETA}`,
];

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

const oneChat = async () => {
  const [pane] = await seed([{ tabs: ["chat:k1"], active: "chat:k1" }], 0, [["k1", "/r"]]);
  say("k1", "Look at src/beta.ts:42 for the fake bug.");
  return pane;
};

const probeId = async (i: number) => {
  const result = mocks.viewerOpen.mock.results[i];
  if (!result) throw new Error(`viewerOpen was not called ${i + 1} times`);
  return ((await result.value) as { id: string }).id;
};

const rightClick = async (link: HTMLElement) => {
  fireEvent.contextMenu(link, { clientX: 40, clientY: 60 });
  return openMenu("File");
};

const choose = async (menu: HTMLElement, name: string) => {
  fireEvent.click(within(menu).getByRole("menuitem", { name }));
  await waitFor(() => expect(screen.queryByRole("menu")).not.toBeInTheDocument());
};

test("link_menu_offers_the_choices (mac)", async () => {
  const pane = await oneChat();
  const menu = await rightClick(await findLink(pane, LINK));
  expect(choiceNames(menu)).toEqual(ALL);
  expect(mocks.openPath).not.toHaveBeenCalled();
  expect(tabs(pane)).toHaveLength(1);

  const before = mocks.viewerOpen.mock.calls.length;
  await choose(menu, OPEN_WITH);
  await waitFor(() => expect(mocks.openWithPick).toHaveBeenCalledTimes(1));
  expect(mocks.viewerOpen.mock.calls[before]).toEqual([BETA]);
  const id = await probeId(before);
  expect(mocks.openWithPick).toHaveBeenCalledWith(id);
  expect(callOrder(mocks.viewerOpen, before)).toBeLessThan(callOrder(mocks.openWithPick));
  await settle();
  expect(tabs(pane)).toHaveLength(1);
  expect(mocks.openPath).not.toHaveBeenCalled();
  expect(mocks.viewerOpenDefault).not.toHaveBeenCalled();

  const next = mocks.viewerOpen.mock.calls.length;
  await choose(await rightClick(await findLink(pane, LINK)), "Open in the default app");
  await waitFor(() => expect(mocks.viewerOpenDefault).toHaveBeenCalledTimes(1));
  expect(mocks.viewerOpen.mock.calls[next]).toEqual([BETA]);
  expect(mocks.viewerOpenDefault).toHaveBeenCalledWith(await probeId(next));
  expect(mocks.openPath).not.toHaveBeenCalled();
  expect(mocks.openWithPick).toHaveBeenCalledTimes(1);
});

test("link_menu_offers_the_choices (linux)", async () => {
  onPlatform("linux");
  const pane = await oneChat();
  const menu = await rightClick(await findLink(pane, LINK));
  expect(choiceNames(menu)).toEqual(ALL.filter((n) => n !== OPEN_WITH));
  await choose(menu, "Open in Peroun");
  await waitFor(() => expect(tabs(pane)).toHaveLength(2));
  expect(mocks.viewerOpen).toHaveBeenCalledWith(BETA);
  expect(mocks.openWithPick).not.toHaveBeenCalled();
});

const focused = () => document.activeElement as HTMLElement;

test("link_menu_keys", async () => {
  const pane = await oneChat();
  const link = await findLink(pane, LINK);
  act(() => link.focus());
  expect(link).toHaveFocus();

  fireEvent.keyDown(link, { key: "F10", shiftKey: true });
  const menu = await openMenu("File");
  const items = within(menu).getAllByRole("menuitem");
  expect(items).toHaveLength(ALL.length);
  await waitFor(() => expect(items).toContain(focused()));
  const first = items.indexOf(focused());
  fireEvent.keyDown(focused(), { key: "ArrowDown" });
  await waitFor(() => expect(focused()).toBe(items[(first + 1) % items.length]));
  fireEvent.keyDown(focused(), { key: "ArrowDown" });
  await waitFor(() => expect(focused()).toBe(items[(first + 2) % items.length]));
  fireEvent.keyDown(focused(), { key: "ArrowUp" });
  await waitFor(() => expect(focused()).toBe(items[(first + 1) % items.length]));

  fireEvent.keyDown(focused(), { key: "Escape" });
  await waitFor(() => expect(screen.queryByRole("menu")).not.toBeInTheDocument());
  await waitFor(async () => expect(await findLink(pane, LINK)).toHaveFocus());

  fireEvent.keyDown(focused(), { key: "ContextMenu" });
  const again = await openMenu("File");
  await waitFor(() => expect(within(again).getAllByRole("menuitem")).toContain(focused()));
  fireEvent.keyDown(focused(), { key: "Escape" });
  await waitFor(() => expect(screen.queryByRole("menu")).not.toBeInTheDocument());
  await waitFor(async () => expect(await findLink(pane, LINK)).toHaveFocus());

  expect(mocks.openWithPick).not.toHaveBeenCalled();
  expect(mocks.viewerOpenDefault).not.toHaveBeenCalled();
  expect(tabs(pane)).toHaveLength(1);
  fireEvent.click(await findLink(pane, LINK));
  await waitFor(() => expect(mocks.viewerOpen).toHaveBeenCalledWith(BETA));
  await waitFor(() => expect(tabs(pane)).toHaveLength(2));
  expect(mocks.openPath).not.toHaveBeenCalled();
});
