import { act, cleanup, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import * as api from "../../src/api";
import type { PdfDoc, PdfPage } from "../../src/viewer/pdf/library";
import * as library from "../../src/viewer/pdf/library";
import { makeWatcher, renderScale } from "../../src/viewer/pdf/Page";
import PdfView from "../../src/viewer/pdf/PdfView";
import * as viewerApi from "../../src/viewer/viewerApi";
import {
  FakeIntersectionObserver,
  fakeBytes,
  fakeFile,
  stubLayout,
  stubObservers,
  trigger,
  VIEW,
  viewProps,
  watchedBoxes,
} from "../media-viewer/helpers";

vi.mock("../../src/api");
vi.mock("../../src/viewer/viewerApi");
vi.mock("../../src/viewer/pdf/library", () => {
  class PdfPasswordError extends Error {}
  return { openPdf: vi.fn(), PdfPasswordError, PDF_OPTIONS: {} };
});

const MAX_PIXELS = 2 ** 25;

type Fake = PdfDoc & { scales: number[] };

function fakeDoc(pages: number, size = { w: 600, h: 800 }, failText = false): Fake {
  const scales: number[] = [];
  const page = async (_n: number): Promise<PdfPage> => ({
    width: size.w,
    height: size.h,
    render: (_c: HTMLCanvasElement, scale: number) => {
      scales.push(scale);
      return { promise: Promise.resolve(), cancel: () => {} };
    },
    text: failText ? () => Promise.reject(new Error("fake text failure")) : async () => "fake",
    textLayer: async () => {},
  });
  return { pages, page, destroy: () => {}, scales };
}

const file = fakeFile({
  id: "vf-fake-pdf-extra",
  name: "kappa-fake.pdf",
  path: "/fake/root/kappa-fake.pdf",
  kind: "pdf",
  mediaType: "application/pdf",
});

let restoreLayout: () => void;

beforeEach(() => {
  vi.spyOn(navigator, "platform", "get").mockReturnValue("MacIntel");
  vi.mocked(viewerApi.viewerBytes).mockReset().mockResolvedValue(fakeBytes());
  vi.mocked(api.viewerOpenDefault).mockReset().mockResolvedValue(undefined);
  vi.mocked(library.openPdf).mockReset();
  restoreLayout = stubLayout();
  stubObservers();
});

afterEach(() => {
  cleanup();
  restoreLayout();
  vi.unstubAllGlobals();
  vi.restoreAllMocks();
});

async function show(doc: Fake) {
  vi.mocked(library.openPdf).mockResolvedValueOnce(doc);
  render(<PdfView {...viewProps(file)} />);
  await waitFor(() => expect(watchedBoxes()).toHaveLength(doc.pages));
}

test("render_scale_keeps_the_canvas_bounded", () => {
  expect(renderScale({ width: 600, height: 800 }, 1.5, 2)).toBe(3);
  const tall = { width: 100, height: 14_400 };
  const s = renderScale(tall, 7.84, 2);
  expect(tall.width * s * tall.height * s).toBeLessThanOrEqual(MAX_PIXELS * (1 + 1e-9));
  expect(s).toBeLessThan(7.84 * 2);
});

test("a_tall_page_renders_within_the_pixel_cap", async () => {
  vi.stubGlobal("devicePixelRatio", 2);
  const doc = fakeDoc(1, { w: 100, h: 14_400 });
  await show(doc);
  await trigger(watchedBoxes()[0], true);
  await waitFor(() => expect(doc.scales).toHaveLength(1));
  const s = doc.scales[0];
  expect(100 * 14_400 * s * s).toBeLessThanOrEqual(MAX_PIXELS * (1 + 1e-9));
  expect(screen.getByRole("region", { name: file.name }).querySelector("canvas")).toHaveAttribute(
    "aria-hidden",
    "true",
  );
});

test("pages_take_focus_and_find_opens_after_a_click", async () => {
  await show(fakeDoc(3));
  const pages = screen.getByRole("region", { name: file.name });
  expect(pages.tabIndex).toBe(0);
  fireEvent.pointerDown(watchedBoxes()[0]);
  expect(document.activeElement).toBe(pages);
  fireEvent.keyDown(pages, { key: "f", code: "KeyF", metaKey: true });
  await waitFor(() => expect(screen.getByRole("searchbox", { name: /find/i })).toHaveFocus());
  expect(screen.getByRole("status")).toHaveTextContent("");
});

test("toolbar_has_one_tab_stop_and_arrow_keys", async () => {
  await show(fakeDoc(3));
  const bar = screen.getByRole("toolbar", { name: "PDF" });
  const stops = () =>
    [...bar.querySelectorAll<HTMLElement>("button, input")].filter((c) => c.tabIndex === 0);
  expect(stops()).toHaveLength(1);
  const next = screen.getByRole("button", { name: "Next page" });
  act(() => next.focus());
  expect(stops()).toEqual([next]);
  fireEvent.keyDown(next, { key: "ArrowRight" });
  expect(screen.getByRole("button", { name: "Fit width" })).toHaveFocus();
  fireEvent.keyDown(document.activeElement as Element, { key: "End" });
  expect(screen.getByRole("button", { name: "Zoom in" })).toHaveFocus();
  fireEvent.keyDown(document.activeElement as Element, { key: "Home" });
  const field = screen.getByRole("textbox", { name: "Page" });
  expect(field).toHaveFocus();
  fireEvent.keyDown(field, { key: "ArrowRight" });
  expect(field).toHaveFocus();
});

test("a_failing_page_text_ends_the_search", async () => {
  await show(fakeDoc(2, undefined, true));
  const pages = screen.getByRole("region", { name: file.name });
  fireEvent.keyDown(pages, { key: "f", code: "KeyF", metaKey: true });
  const field = await screen.findByRole("searchbox", { name: /find/i });
  fireEvent.change(field, { target: { value: "fake" } });
  fireEvent.keyDown(field, { key: "Enter" });
  await waitFor(() => expect(screen.getByRole("status")).toHaveTextContent("No more matches"));
});

test("observers_follow_a_new_view_height", () => {
  const root = document.createElement("div");
  const watcher = makeWatcher(() => root);
  watcher.watch(document.createElement("div"), () => {});
  const margins = () => FakeIntersectionObserver.all.map((o) => o.rootMargin);
  expect(margins()).toEqual([`${VIEW.h}px 0px`, `${3 * VIEW.h}px 0px`]);
  watcher.resize();
  expect(FakeIntersectionObserver.all).toHaveLength(2);
  const saved = VIEW.h;
  VIEW.h = saved * 2;
  try {
    watcher.resize();
  } finally {
    VIEW.h = saved;
  }
  const fresh = FakeIntersectionObserver.all.slice(2);
  expect(fresh.map((o) => o.rootMargin)).toEqual([`${2 * saved}px 0px`, `${6 * saved}px 0px`]);
  expect(fresh.every((o) => o.targets.size === 1)).toBe(true);
  expect(FakeIntersectionObserver.all.slice(0, 2).every((o) => o.targets.size === 0)).toBe(true);
});
