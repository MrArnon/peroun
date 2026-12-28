// @ts-expect-error the UI's types leave out Node.js
import { readFileSync } from "node:fs";
import { cleanup, waitFor, within } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { installMatchMedia, tauri } from "../theme/harness";
import { resetViewerApi, settle, tabs, tabTexts, usePlatform } from "../viewer-routing/helpers";
import { mocks, resetApi } from "../workspace/helpers";
import {
  at,
  dragOver,
  dropAt,
  dropHint,
  dropped,
  emit,
  files,
  PATHS,
  RATIO,
  RIGHT_BODY,
  RIGHT_COMPOSER,
  resetDrop,
  twoPanes,
} from "./helpers";

vi.mock("@xterm/xterm", async () => (await import("../workspace/helpers")).xtermMock());
vi.mock("@xterm/addon-fit", async () => (await import("../workspace/helpers")).fitMock());
vi.mock("../../src/api", async () => (await import("../workspace/helpers")).createApiMock());
vi.mock("../../src/viewer/ViewerSlot", async () =>
  (await import("../viewer-routing/helpers")).viewerSlotMock(),
);
vi.mock("@tauri-apps/api/webview", async () => (await import("./helpers")).webviewMock());

await import("../../src/api");

vi.setConfig({ testTimeout: 15_000 });

const MORE = "10 of 14 files opened";
const FOLDERS = "Folders open from the sidebar";

let ratio: PropertyDescriptor | undefined;

beforeEach(() => {
  resetApi();
  resetViewerApi();
  resetDrop();
  localStorage.clear();
  tauri.setTheme.mockReset();
  tauri.setTheme.mockResolvedValue(undefined);
  installMatchMedia(false);
  usePlatform(true);
  ratio = Object.getOwnPropertyDescriptor(window, "devicePixelRatio");
  Object.defineProperty(window, "devicePixelRatio", { configurable: true, value: RATIO });
});

afterEach(() => {
  cleanup();
  vi.restoreAllMocks();
  localStorage.clear();
  if (ratio) Object.defineProperty(window, "devicePixelRatio", ratio);
  else delete (window as { devicePixelRatio?: number }).devicePixelRatio;
});

const hidden = (el: HTMLElement) => el.closest('[aria-hidden="true"]') !== null;

test("pane_shows_drop_to_open", async () => {
  const [left, right] = await twoPanes();
  expect(dropHint(right)).toBeNull();

  dragOver(RIGHT_BODY);
  const hint = await waitFor(() => {
    const found = dropHint(right);
    expect(found).not.toBeNull();
    return found as HTMLElement;
  });
  expect(hidden(hint)).toBe(true);
  expect(dropHint(left)).toBeNull();

  emit({ type: "over", position: at(RIGHT_COMPOSER) });
  await waitFor(() => expect(dropHint(right)).toBeNull());

  emit({ type: "over", position: at(RIGHT_BODY) });
  await waitFor(() => expect(dropHint(right)).not.toBeNull());
  emit({ type: "leave" });
  await waitFor(() => expect(dropHint(right)).toBeNull());
  expect(mocks.viewerOpenDropped).not.toHaveBeenCalled();

  const css: string = readFileSync(
    new URL("../../src/workspace/drop/paneDrop.css", import.meta.url),
    "utf8",
  );
  expect(css).toMatch(/var\(--focus-ring\)/);
  expect(css).toMatch(/\b2px\b/);
  expect(css).toMatch(/inset|outline-offset:\s*-2px/);
});

test("message_box_drops_win", async () => {
  const [left, right] = await twoPanes();
  dragOver(RIGHT_COMPOSER);
  await settle();
  expect(dropHint(right)).toBeNull();
  expect(dropHint(left)).toBeNull();

  emit({ type: "drop", paths: PATHS, position: at(RIGHT_COMPOSER) });
  await waitFor(() => expect(mocks.attachmentAddPaths).toHaveBeenCalledWith("k2", PATHS));
  await settle();
  expect(mocks.viewerOpenDropped).not.toHaveBeenCalled();
  expect(tabs(left)).toHaveLength(1);
  expect(tabs(right)).toHaveLength(1);
});

test("dropped_files_open_in_that_pane", async () => {
  mocks.viewerOpenDropped.mockResolvedValue(dropped(files(PATHS)));
  const [left, right] = await twoPanes();
  dropAt(RIGHT_BODY);

  await waitFor(() => expect(mocks.viewerOpenDropped).toHaveBeenCalledWith(PATHS));
  expect(mocks.viewerOpenDropped).toHaveBeenCalledTimes(1);
  await waitFor(() => expect(tabs(right)).toHaveLength(3));
  const texts = tabTexts(right);
  expect(texts.some((t) => /alpha\.ts/.test(t))).toBe(true);
  expect(texts.some((t) => /beta\.md/.test(t))).toBe(true);
  expect(tabs(left)).toHaveLength(1);
  expect(tabTexts(left).some((t) => /alpha\.ts|beta\.md/.test(t))).toBe(false);
  expect(mocks.attachmentAddPaths).not.toHaveBeenCalled();
  expect(dropHint(right)).toBeNull();
});

test("more_than_ten_say_so", async () => {
  const paths = Array.from({ length: 14 }, (_, i) => `/fake/drop/note-${i + 10}.txt`);
  mocks.viewerOpenDropped.mockResolvedValue(dropped(files(paths.slice(0, 10)), { more: 4 }));
  const [left, right] = await twoPanes();
  dropAt(RIGHT_BODY, paths);

  await waitFor(() => expect(mocks.viewerOpenDropped).toHaveBeenCalledWith(paths));
  expect(await within(right).findByText(MORE)).toBeInTheDocument();
  await waitFor(() => expect(tabs(right)).toHaveLength(11));
  expect(within(left).queryByText(MORE)).toBeNull();
  expect(tabs(left)).toHaveLength(1);
});

test("folders_say_where_they_open", async () => {
  const folder = ["/fake/drop/folder"];
  mocks.viewerOpenDropped.mockResolvedValue(dropped([], { folders: 1 }));
  const [left, right] = await twoPanes();
  dropAt(RIGHT_BODY, folder);

  await waitFor(() => expect(mocks.viewerOpenDropped).toHaveBeenCalledWith(folder));
  expect(await within(right).findByText(FOLDERS)).toBeInTheDocument();
  expect(within(left).queryByText(FOLDERS)).toBeNull();
  await settle();
  expect(tabs(right)).toHaveLength(1);
  expect(tabs(left)).toHaveLength(1);
  expect(within(right).queryByText(MORE)).toBeNull();
});
