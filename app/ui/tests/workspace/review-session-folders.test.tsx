import { act, cleanup, fireEvent } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import type { SessionLinks } from "../../src/viewer/openFile";
import { installMatchMedia, tauri } from "../theme/harness";
import { fakeFile, resetViewerApi, seed, shownSlot, usePlatform } from "../viewer-routing/helpers";
import { mocks, resetApi } from "../workspace/helpers";

const captured = vi.hoisted(() => ({
  links: new Map<string, unknown>(),
  cwd: new Map<string, string | null>(),
  stores: [] as unknown[],
}));

vi.mock("@xterm/xterm", async () => (await import("../workspace/helpers")).xtermMock());
vi.mock("@xterm/addon-fit", async () => (await import("../workspace/helpers")).fitMock());
vi.mock("../../src/api", async () => (await import("../workspace/helpers")).createApiMock());
vi.mock("../../src/chat/sessionStore", async (importOriginal) => {
  const real = await importOriginal<typeof import("../../src/chat/sessionStore")>();
  return {
    ...real,
    createChatStore: () => {
      const store = real.createChatStore();
      captured.stores.push(store);
      return store;
    },
  };
});
vi.mock("../../src/viewer/ViewerSlot", async () => {
  const { createElement, useContext } = await import("react");
  const { SessionLinksContext } = await import("../../src/viewer/openFile");
  const ViewerSlot = (p: { path: string; cwd: string | null; visible: boolean }) => {
    captured.links.set(p.path, useContext(SessionLinksContext));
    captured.cwd.set(p.path, p.cwd);
    return createElement(
      "div",
      { "data-testid": "fake-viewer-slot", "data-path": p.path, "data-visible": String(p.visible) },
      `Fake viewer for ${p.path}`,
    );
  };
  return { ViewerSlot, default: ViewerSlot };
});

await import("../../src/api");

vi.setConfig({ testTimeout: 20_000 });

beforeEach(() => {
  resetApi();
  resetViewerApi();
  captured.links.clear();
  captured.cwd.clear();
  captured.stores.length = 0;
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

const linksOf = (path: string): SessionLinks => {
  const links = captured.links.get(path) as SessionLinks | null | undefined;
  if (!links) throw new Error(`no session links for ${path}`);
  return links;
};

const commandO = () =>
  act(() => {
    fireEvent.keyDown(document.body, { key: "o", code: "KeyO", metaKey: true });
  });

const openPicked = async (path: string, id: string) => {
  mocks.viewerPick.mockResolvedValue(fakeFile(path, { id }));
  await commandO();
  await shownSlot(path);
};

test("review_sessions_take_folders_ending_in_a_separator", async () => {
  await seed([{ tabs: ["chat:k1", "chat:k2", "chat:k3"], active: "chat:k1" }], 0, [
    ["k1", "/"],
    ["k2", "/work/"],
    ["k3", "/other/"],
  ]);
  const path = "/work/fake.ts";
  await openPicked(path, "fake-pick-1");
  const keys = linksOf(path)
    .reviewSessions(path)
    .map((s) => s.key)
    .sort();
  expect(keys).toEqual(["k1", "k2"]);
});

test("review_sessions_compare_drive_paths_without_case", async () => {
  await seed([{ tabs: ["chat:k1", "chat:k2"], active: "chat:k1" }], 0, [
    ["k1", "C:\\Work"],
    ["k2", "C:\\Workshop"],
  ]);
  const path = "c:\\work\\fake.ts";
  await openPicked(path, "fake-pick-1");
  expect(
    linksOf(path)
      .reviewSessions(path)
      .map((s) => s.key),
  ).toEqual(["k1"]);
});
