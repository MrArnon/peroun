import { act, cleanup, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import * as api from "../../src/api";
import * as library from "../../src/viewer/pdf/library";
import PdfView from "../../src/viewer/pdf/PdfView";
import * as viewerApi from "../../src/viewer/viewerApi";
import {
  fakeBytes,
  fakeFile,
  stubLayout,
  stubObservers,
  VIEW,
  viewProps,
} from "../media-viewer/helpers";
import {
  assignedHeight,
  fakeDoc,
  GAP,
  heightOf,
  heights,
  laidOut,
  laidOutBoxes,
  mountedPages,
  pageBoxes,
  recordHeights,
  SPAN,
  spacers,
} from "./helpers";

vi.mock("../../src/api");
vi.mock("../../src/viewer/viewerApi");
vi.mock("../../src/viewer/pdf/library", () => {
  class PdfPasswordError extends Error {}
  return { openPdf: vi.fn(), PdfPasswordError, PDF_OPTIONS: {} };
});

const file = fakeFile({
  id: "vf-fake-span",
  name: "span-fake.pdf",
  path: "/fake/root/span-fake.pdf",
  kind: "pdf",
  mediaType: "application/pdf",
});

// Fit width at 800 px makes a 600 × 800 page 1024 px tall.
const PAGE = 1024;

let restoreLayout: () => void;
let restoreHeights: () => void;

beforeEach(() => {
  vi.spyOn(navigator, "platform", "get").mockReturnValue("MacIntel");
  vi.mocked(viewerApi.viewerBytes).mockReset().mockResolvedValue(fakeBytes());
  vi.mocked(api.viewerOpenDefault).mockReset().mockResolvedValue(undefined);
  vi.mocked(library.openPdf).mockReset();
  restoreLayout = stubLayout();
  restoreHeights = recordHeights();
  stubObservers();
});

afterEach(() => {
  cleanup();
  restoreHeights();
  restoreLayout();
  vi.unstubAllGlobals();
  vi.restoreAllMocks();
});

const open = async (pages: number, heightOfPage?: (n: number) => number) => {
  vi.mocked(library.openPdf).mockResolvedValueOnce(fakeDoc(pages, heightOfPage));
  render(<PdfView {...viewProps(file)} />);
  await waitFor(() => expect(mountedPages()).toContain(1));
  const scroller = screen.getByRole("region", { name: file.name });
  Object.defineProperty(scroller, "scrollHeight", {
    configurable: true,
    get: () => Math.max(laidOut(), VIEW.h),
  });
  const field = () => screen.getByRole("textbox", { name: "Page" }) as HTMLInputElement;
  return { scroller, field };
};

const goTo = async (field: HTMLInputElement, page: number) => {
  fireEvent.change(field, { target: { value: String(page) } });
  fireEvent.keyDown(field, { key: "Enter" });
  await waitFor(() => expect(mountedPages()).toContain(page));
};

const noNegative = (label: string) => {
  for (const el of laidOutBoxes()) {
    const value = assignedHeight(el);
    expect(value, `${label}: a height jsdom can keep`).not.toMatch(/^\s*-/);
    expect(heightOf(el), `${label}: ${value}`).toBeGreaterThanOrEqual(0);
  }
};

const underSpan = (label: string) => {
  expect(heights(), `${label}: the pages' and spacers' heights`).toBeLessThanOrEqual(SPAN);
  expect(laidOut(), `${label}: with the gaps`).toBeLessThanOrEqual(SPAN);
};

test("the_layout_never_passes_the_span", async () => {
  const { field } = await open(100_000);
  await waitFor(() => expect(mountedPages()).toEqual([1, 2, 3]));
  await waitFor(() => expect(pageBoxes().map(heightOf)).toEqual([PAGE, PAGE, PAGE]));
  expect(spacers().length, "the pages after the third are a spacer").toBeGreaterThan(0);
  underSpan("three pages of 1,024 px");
  expect(laidOut(), "the layout still fills the span").toBeGreaterThan(SPAN - 2 * (PAGE + GAP));
  noNegative("three pages of 1,024 px");

  for (const page of [90_000, 100_000]) {
    await goTo(field(), page);
    underSpan(`at page ${page}`);
    noNegative(`at page ${page}`);
  }
});

test("the_layout_never_passes_the_span: a page taller than the rest", async () => {
  await open(100_000, (n) => (n === 2 ? 1600 : 800));
  await waitFor(() => expect(mountedPages()).toEqual([1, 2, 3]));
  await waitFor(() => expect(pageBoxes().map(heightOf)).toEqual([PAGE, 2 * PAGE, PAGE]));
  underSpan("a second page of 2,048 px");
  noNegative("a second page of 2,048 px");
});

test("a_short_document_has_no_negative_spacer", async () => {
  const cases: [string, (n: number) => number, number[]][] = [
    ["two equal pages", () => 800, [PAGE, PAGE]],
    ["a taller second page", (n) => (n === 2 ? 1600 : 800), [PAGE, 2 * PAGE]],
    ["a taller first page", (n) => (n === 1 ? 1600 : 800), [2 * PAGE, PAGE]],
  ];
  for (const [label, pageHeight, expected] of cases) {
    await open(2, pageHeight);
    await waitFor(() => expect(mountedPages(), label).toEqual([1, 2]));
    await waitFor(() => expect(pageBoxes().map(heightOf), label).toEqual(expected));
    for (const spacer of spacers()) {
      expect(assignedHeight(spacer), `${label}: spacer`).not.toMatch(/^\s*-/);
      expect(heightOf(spacer), `${label}: spacer`).toBeGreaterThanOrEqual(0);
    }
    noNegative(label);
    cleanup();
  }
});

const scrollToEnd = async (scroller: HTMLElement, field: () => HTMLInputElement, last: number) => {
  let still = 0;
  for (let i = 0; i < 60 && still < 2 && !mountedPages().includes(last); i++) {
    const before = field().value;
    scroller.scrollTop = Math.max(0, scroller.scrollHeight - VIEW.h);
    await act(async () => {
      fireEvent.scroll(scroller);
    });
    const moved = await waitFor(() => expect(field().value).not.toBe(before), { timeout: 1000 })
      .then(() => true)
      .catch(() => false);
    still = moved ? 0 : still + 1;
  }
  await waitFor(() => expect(mountedPages()).toContain(last));
};

const bottomOf = (page: number) => {
  const boxes = laidOutBoxes();
  const box = document.querySelector<HTMLElement>(`.pdf-page[data-page="${page}"]`);
  expect(box, `page ${page} is rendered`).not.toBeNull();
  const index = boxes.indexOf(box as HTMLElement);
  expect(index, `page ${page} is laid out`).toBeGreaterThanOrEqual(0);
  const top = boxes.slice(0, index).reduce((sum, el) => sum + heightOf(el) + GAP, 0);
  return top + heightOf(box as HTMLElement);
};

test("scrolling_to_the_last_page_still_shows_it", async () => {
  const { scroller, field } = await open(40, (n) => (n === 40 ? 1600 : 800));
  await scrollToEnd(scroller, field, 40);
  expect(document.querySelector('.pdf-page[data-page="40"]')).not.toBeNull();
  noNegative("forty pages at the end");
});

test("scrolling_to_the_last_page_still_shows_it: a document taller than the span", {
  timeout: 60_000,
}, async () => {
  const { scroller, field } = await open(100_000);
  await waitFor(() => expect(mountedPages()).toEqual([1, 2, 3]));
  await scrollToEnd(scroller, field, 100_000);
  expect(document.querySelector('.pdf-page[data-page="100000"]')).not.toBeNull();
  expect(bottomOf(100_000), "the last page ends inside the span").toBeLessThanOrEqual(SPAN);
  underSpan("at the end");
  noNegative("at the end");
});
