import { cleanup, fireEvent, waitFor, within } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { viewerTabId } from "../../src/workspace/store";
import { installMatchMedia, tauri } from "../theme/harness";
import { mocks, resetApi } from "../workspace/helpers";
import {
  allTabsNamed,
  findLink,
  LINKS_KEY,
  resetViewerApi,
  say,
  seed,
  settle,
  shownSlot,
  slots,
  tabs,
  tabTexts,
  usePlatform,
} from "./helpers";

const touched = vi.hoisted(() => ({ touchedFiles: vi.fn() }));

vi.mock("@xterm/xterm", async () => (await import("../workspace/helpers")).xtermMock());
vi.mock("@xterm/addon-fit", async () => (await import("../workspace/helpers")).fitMock());
vi.mock("../../src/api", async () => (await import("../workspace/helpers")).createApiMock());
vi.mock("../../src/viewer/ViewerSlot", async () => (await import("./helpers")).viewerSlotMock());
vi.mock("../../src/changes/touched", () => touched);

await import("../../src/api");

vi.setConfig({ testTimeout: 15_000 });

const BETA = "/r/src/beta.ts";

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

const oneChat = async () => {
  const [pane] = await seed([{ tabs: ["chat:k1"], active: "chat:k1" }], 0, [["k1", "/r"]]);
  say("k1", "Look at src/beta.ts:42 for the fake bug.");
  return pane;
};

test("link_opens_a_viewer_tab_at_the_line", async () => {
  const pane = await oneChat();
  fireEvent.click(await findLink(pane, "src/beta.ts:42"));

  await waitFor(() => expect(mocks.viewerOpen).toHaveBeenCalledWith(BETA));
  await waitFor(() => expect(tabs(pane)).toHaveLength(2));
  expect(tabTexts(pane)[1]).toMatch(/beta\.ts/);
  await waitFor(() => expect(tabs(pane)[1]).toHaveAttribute("aria-selected", "true"));

  const slot = await shownSlot(BETA);
  expect(slot.dataset.line).toBe("42");
  expect(slot.dataset.mode).toBe("file");
  expect(slot.dataset.cwd).toBe("/r");
  await waitFor(() => expect(mocks.viewerClose).toHaveBeenCalledWith("fake-probe-1"));
  expect(mocks.openPath).not.toHaveBeenCalled();
});

test("modifier_click_uses_the_default_app", async () => {
  usePlatform(true);
  let pane = await oneChat();
  fireEvent.click(await findLink(pane, "src/beta.ts:42"), { metaKey: true });
  await waitFor(() => expect(mocks.openPath).toHaveBeenCalledWith(BETA));
  await settle();
  expect(mocks.viewerOpen).not.toHaveBeenCalled();
  expect(tabs(pane)).toHaveLength(1);
  expect(slots(BETA)).toHaveLength(0);

  cleanup();
  vi.restoreAllMocks();
  resetApi();
  resetViewerApi();
  localStorage.clear();
  usePlatform(false);
  pane = await oneChat();
  fireEvent.click(await findLink(pane, "src/beta.ts:42"), { ctrlKey: true });
  await waitFor(() => expect(mocks.openPath).toHaveBeenCalledWith(BETA));
  await settle();
  expect(mocks.viewerOpen).not.toHaveBeenCalled();
  expect(tabs(pane)).toHaveLength(1);
  expect(slots(BETA)).toHaveLength(0);
});

test("setting_off_uses_the_default_app", async () => {
  localStorage.setItem(LINKS_KEY, "system");
  const pane = await oneChat();
  fireEvent.click(await findLink(pane, "src/beta.ts:42"));
  await waitFor(() => expect(mocks.openPath).toHaveBeenCalledWith(BETA));
  await settle();
  expect(mocks.viewerOpen).not.toHaveBeenCalled();
  expect(tabs(pane)).toHaveLength(1);
});

test("other_kind_goes_to_the_default_app", async () => {
  mocks.viewerOpen.mockImplementation((path: string) =>
    Promise.resolve({
      id: "fake-other-1",
      path,
      name: "beta.ts",
      kind: "other",
      bytes: 12,
      modifiedMs: 1000,
      mediaType: null,
      language: null,
      tooLarge: false,
      repo: null,
      relative: null,
      quickLook: false,
    }),
  );
  const pane = await oneChat();
  fireEvent.click(await findLink(pane, "src/beta.ts:42"));
  await waitFor(() => expect(mocks.viewerOpenDefault).toHaveBeenCalledWith("fake-other-1"));
  await settle();
  expect(tabs(pane)).toHaveLength(1);
  expect(slots(BETA)).toHaveLength(0);
});

test("refused_link_falls_back_to_the_default_app", async () => {
  mocks.viewerOpen.mockRejectedValue("Peroun cannot open this file here");
  const pane = await oneChat();
  fireEvent.click(await findLink(pane, "src/beta.ts:42"));
  await waitFor(() => expect(mocks.openPath).toHaveBeenCalledWith(BETA));
  await settle();
  expect(tabs(pane)).toHaveLength(1);
  expect(slots(BETA)).toHaveLength(0);
});

test("one_tab_per_file", async () => {
  resetViewerApi({ "/r/link/a.ts": "/r/a.ts" });
  const [left, right] = await seed(
    [
      { tabs: ["chat:k1"], active: "chat:k1" },
      { tabs: ["chat:k2"], active: "chat:k2" },
    ],
    0,
    [
      ["k1", "/r"],
      ["k2", "/r"],
    ],
  );
  say("k1", "First see src/beta.ts:42 here.");
  say("k2", "Second see src/beta.ts:42 there.");
  fireEvent.click(await findLink(left, "src/beta.ts:42"));
  await waitFor(() => expect(tabs(left)).toHaveLength(2));
  fireEvent.click(tabs(left)[0]);
  await waitFor(() => expect(tabs(left)[1]).toHaveAttribute("aria-selected", "false"));

  fireEvent.click(await findLink(right, "src/beta.ts:42"));
  await waitFor(() => expect(mocks.viewerOpen).toHaveBeenCalledTimes(2));
  await waitFor(() => expect(tabs(left)[1]).toHaveAttribute("aria-selected", "true"));
  expect(tabs(right)).toHaveLength(1);
  expect(allTabsNamed(/beta\.ts/)).toHaveLength(1);

  fireEvent.click(tabs(left)[0]);
  say("k1", "Then link/a.ts as well.");
  fireEvent.click(await findLink(left, "link/a.ts"));
  await waitFor(() => expect(mocks.viewerOpen).toHaveBeenCalledWith("/r/link/a.ts"));
  await waitFor(() => expect(allTabsNamed(/(^|\s)a\.ts/)).toHaveLength(1));
  expect((await shownSlot("/r/a.ts")).dataset.mode).toBe("file");

  fireEvent.click(tabs(left)[0]);
  fireEvent.click(await within(left).findByRole("button", { name: /^Changes, 1 file/ }));
  fireEvent.click(await within(left).findByRole("button", { name: "Open" }, { timeout: 3000 }));
  await waitFor(() => expect(mocks.viewerOpen).toHaveBeenCalledWith("/r/a.ts"));
  await waitFor(() => expect(slots("/r/a.ts")[0]?.dataset.mode).toBe("diff"));
  expect(allTabsNamed(/(^|\s)a\.ts/)).toHaveLength(1);
  expect(slots("/r/a.ts")).toHaveLength(1);
  expect(viewerTabId("/r/a.ts")).toBe("viewer:/r/a.ts");
});

test("reopening_moves_to_the_new_line", async () => {
  const [pane] = await seed([{ tabs: ["chat:k1"], active: "chat:k1" }], 0, [["k1", "/r"]]);
  say("k1", "Start at src/beta.ts:42 then src/beta.ts:7 later.");
  fireEvent.click(await findLink(pane, "src/beta.ts:42"));
  expect((await shownSlot(BETA)).dataset.line).toBe("42");

  fireEvent.click(tabs(pane)[0]);
  fireEvent.click(await findLink(pane, "src/beta.ts:7"));
  await waitFor(() => expect(mocks.viewerOpen).toHaveBeenCalledTimes(2));
  await waitFor(() => expect(slots(BETA)[0]?.dataset.line).toBe("7"));
  expect(slots(BETA)).toHaveLength(1);
  expect(tabs(pane)).toHaveLength(2);
  await waitFor(() => expect(tabs(pane)[1]).toHaveAttribute("aria-selected", "true"));
});

test("opens_beside_the_source_tab", async () => {
  const [left, right] = await seed(
    [
      { tabs: ["chat:k1"], active: "chat:k1" },
      { tabs: ["chat:k2", "chat:k3", "chat:k4"], active: "chat:k2" },
    ],
    0,
    [
      ["k1", "/q"],
      ["k2", "/r"],
      ["k3", "/s"],
      ["k4", "/t"],
    ],
  );
  say("k2", "Open src/beta.ts:42 please.");
  fireEvent.click(await findLink(right, "src/beta.ts:42"));
  await waitFor(() => expect(tabs(right)).toHaveLength(4));
  expect(tabTexts(right)[1]).toMatch(/beta\.ts/);
  expect(tabTexts(right).filter((t) => /beta\.ts/.test(t))).toHaveLength(1);
  expect(tabs(left)).toHaveLength(1);
});
