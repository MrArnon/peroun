import { act, cleanup, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import * as api from "../../src/api";
import type { PdfDoc, PdfPage } from "../../src/viewer/pdf/library";
import * as library from "../../src/viewer/pdf/library";
import PdfView from "../../src/viewer/pdf/PdfView";
import * as viewerApi from "../../src/viewer/viewerApi";
import {
  fakeBytes,
  fakeFile,
  scrollIntoView,
  stubLayout,
  stubObservers,
  trigger,
  VIEW,
  viewProps,
  watchedBoxes,
} from "./helpers";

vi.mock("../../src/api");
vi.mock("../../src/viewer/viewerApi");
vi.mock("../../src/viewer/pdf/library", () => {
  class PdfPasswordError extends Error {}
  return { openPdf: vi.fn(), PdfPasswordError, PDF_OPTIONS: {} };
});

const PAGE = { w: 600, h: 800 };

type FakeDoc = PdfDoc & {
  destroy: ReturnType<typeof vi.fn>;
  rendered: number[];
  cancel: ReturnType<typeof vi.fn>;
};

function fakeDoc(pages: number, texts: string[] = [], hang = false): FakeDoc {
  const rendered: number[] = [];
  const cancel = vi.fn();
  const made = new Map<number, PdfPage>();
  const make = (n: number): PdfPage => ({
    width: PAGE.w,
    height: PAGE.h,
    render: vi.fn((_canvas: HTMLCanvasElement, _scale: number) => {
      rendered.push(n);
      return { promise: hang ? new Promise<void>(() => {}) : Promise.resolve(), cancel };
    }),
    text: vi.fn(async () => texts[n - 1] ?? `fake words ${n}`),
    textLayer: vi.fn(async (container: HTMLElement) => {
      const span = document.createElement("span");
      span.textContent = texts[n - 1] ?? `fake words ${n}`;
      container.appendChild(span);
    }),
  });
  const page = vi.fn(async (n: number) => {
    if (!made.has(n)) made.set(n, make(n));
    return made.get(n) as PdfPage;
  });
  return { pages, page, destroy: vi.fn<() => void>(), rendered, cancel };
}

const file = fakeFile({
  id: "vf-fake-pdf",
  name: "iota-fake.pdf",
  path: "/fake/root/iota-fake.pdf",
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

const pageField = () =>
  (screen.queryByRole("spinbutton") ??
    screen.getByRole("textbox", { name: /page/i })) as HTMLInputElement;

const flat = (el: Element) => (el.textContent ?? "").replace(/\s+/g, " ").trim();

// "Page 3 of 20" as one text, or "Page [3] of 20" with the number in the field.
const expectPage = (page: number, total: number) =>
  waitFor(() => {
    const whole = [...document.body.querySelectorAll("*")].filter((el) =>
      /^Page \d+ of \d+$/.test(flat(el)),
    );
    if (whole.length > 0) {
      expect(whole.map(flat)).toContain(`Page ${page} of ${total}`);
    } else {
      expect(pageField().value).toBe(String(page));
      expect(flat(document.body)).toMatch(new RegExp(`\\bof ${total}\\b`));
    }
  });

const button = (name: RegExp) => screen.getByRole("button", { name });

async function show(doc: FakeDoc, reloadKey = 0) {
  vi.mocked(library.openPdf).mockResolvedValueOnce(doc);
  const view = render(<PdfView {...viewProps(file, reloadKey)} />);
  await waitFor(() => expect(watchedBoxes()).toHaveLength(Math.min(doc.pages, 3)));
  return view;
}

const boxWidth = (el: Element) => Number.parseFloat((el as HTMLElement).style.width);

const released = (box: Element) => {
  const canvas = box.querySelector("canvas");
  return canvas === null || (canvas.width === 0 && canvas.height === 0);
};

async function jumpTo(page: number) {
  const field = pageField();
  fireEvent.change(field, { target: { value: String(page) } });
  fireEvent.keyDown(field, { key: "Enter", code: "Enter" });
  await act(async () => {});
}

test("pages_render_when_visible", async () => {
  const doc = fakeDoc(20);
  await show(doc);
  const boxes = watchedBoxes();
  await trigger(boxes[0], true);
  await trigger(boxes[1], true);
  await waitFor(() => expect([...new Set(doc.rendered)].sort()).toEqual([1, 2]));
  expect(boxes[0].querySelector("canvas")).not.toBeNull();
  expect(boxes[1].querySelector("canvas")).not.toBeNull();

  await trigger(boxes[2], true);
  await trigger(boxes[0], false);
  await waitFor(() => expect(doc.rendered).toContain(3));
  await waitFor(() => expect(released(watchedBoxes()[0])).toBe(true));
  expect(released(watchedBoxes()[1])).toBe(false);
  expect(new Set(doc.rendered)).toEqual(new Set([1, 2, 3]));
});

test("page_jump_and_count", async () => {
  await show(fakeDoc(20));
  await expectPage(1, 20);
  await jumpTo(7);
  await expectPage(7, 20);
  const box7 = document.querySelector('.pdf-page[data-page="7"]') as Element;
  const scrolled =
    scrollIntoView.mock.contexts.some((el) => box7.contains(el as Element)) ||
    [...document.body.querySelectorAll("*")].some((el) => el.scrollTop > 0);
  expect(scrolled).toBe(true);
  fireEvent.click(button(/^next( page)?$/i));
  await expectPage(8, 20);
  fireEvent.click(button(/^previous( page)?$/i));
  await expectPage(7, 20);
});

test("pdf_zoom", async () => {
  await show(fakeDoc(20));
  await waitFor(() => expect(boxWidth(watchedBoxes()[0])).toBeGreaterThan(0));
  const fitted = boxWidth(watchedBoxes()[0]);
  expect(fitted).toBeGreaterThan(0.85 * VIEW.w);
  expect(fitted).toBeLessThanOrEqual(VIEW.w);
  fireEvent.click(button(/^zoom in$/i));
  await waitFor(() => expect(boxWidth(watchedBoxes()[0])).toBeGreaterThan(fitted));
  expect(boxWidth(watchedBoxes()[1])).toBeGreaterThan(fitted);
  fireEvent.click(button(/^100\s?%$/));
  await waitFor(() => expect(boxWidth(watchedBoxes()[0])).toBeCloseTo(PAGE.w));
  fireEvent.click(button(/^fit width$/i));
  await waitFor(() => expect(boxWidth(watchedBoxes()[0])).toBeCloseTo(fitted));
});

const findField = () =>
  screen.queryByRole("searchbox") ?? screen.getByRole("textbox", { name: /find/i });

test("pdf_find_moves_to_the_page", async () => {
  await show(fakeDoc(3, ["a", "b", "alpha"]));
  await expectPage(1, 3);
  fireEvent.keyDown(watchedBoxes()[0], { key: "f", code: "KeyF", metaKey: true });
  const field = await waitFor(findField);
  fireEvent.change(field, { target: { value: "ALPHA" } });
  fireEvent.keyDown(field, { key: "Enter", code: "Enter" });
  await expectPage(3, 3);
  expect(screen.queryByText("No more matches")).toBeNull();
  fireEvent.keyDown(findField(), { key: "Enter", code: "Enter" });
  expect(await screen.findByText("No more matches")).toBeInTheDocument();
  await expectPage(3, 3);
});

test("password_pdf_says_so", async () => {
  vi.mocked(library.openPdf).mockRejectedValueOnce(
    new library.PdfPasswordError("fake password needed"),
  );
  render(<PdfView {...viewProps(file)} />);
  expect(await screen.findByText("This PDF is protected by a password")).toBeInTheDocument();
  expect(screen.queryByText("This PDF could not be shown")).toBeNull();
  fireEvent.click(screen.getByRole("button", { name: "Open in default app" }));
  await waitFor(() => expect(api.viewerOpenDefault).toHaveBeenCalledWith("vf-fake-pdf"));
});

test("pdf_is_destroyed_on_unmount", async () => {
  const doc = fakeDoc(20, [], true);
  const view = await show(doc);
  await trigger(watchedBoxes()[0], true);
  await waitFor(() => expect(doc.rendered).toContain(1));
  expect(doc.destroy).not.toHaveBeenCalled();
  view.unmount();
  expect(doc.destroy).toHaveBeenCalledTimes(1);
  expect(doc.cancel).toHaveBeenCalled();
});

test("pdf_reload_keeps_the_page", async () => {
  const first = fakeDoc(20);
  const view = await show(first);
  await jumpTo(7);
  await expectPage(7, 20);

  const second = fakeDoc(20);
  vi.mocked(library.openPdf).mockResolvedValueOnce(second);
  view.rerender(<PdfView {...viewProps(file, 1)} />);
  await waitFor(() => expect(library.openPdf).toHaveBeenCalledTimes(2));
  expect(viewerApi.viewerBytes).toHaveBeenCalledTimes(2);
  await waitFor(() => expect(first.destroy).toHaveBeenCalled());
  await waitFor(() =>
    expect(watchedBoxes().map((b) => b.getAttribute("data-page"))).toContain("7"),
  );
  await expectPage(7, 20);

  const third = fakeDoc(5);
  vi.mocked(library.openPdf).mockResolvedValueOnce(third);
  view.rerender(<PdfView {...viewProps(file, 2)} />);
  await waitFor(() => expect(watchedBoxes().at(-1)?.getAttribute("data-page")).toBe("5"));
  await expectPage(5, 5);
  expect(second.destroy).toHaveBeenCalled();
  expect(third.destroy).not.toHaveBeenCalled();
});
