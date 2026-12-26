import { act, cleanup, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import * as api from "../../src/api";
import type { PdfDoc, PdfPage } from "../../src/viewer/pdf/library";
import * as library from "../../src/viewer/pdf/library";
import PdfView from "../../src/viewer/pdf/PdfView";
import * as viewerApi from "../../src/viewer/viewerApi";
import { fakeBytes, fakeFile, stubLayout, stubObservers, viewProps } from "../media-viewer/helpers";

vi.mock("../../src/api");
vi.mock("../../src/viewer/viewerApi");
vi.mock("../../src/viewer/pdf/library", () => {
  class PdfPasswordError extends Error {}
  return { openPdf: vi.fn(), PdfPasswordError, PDF_OPTIONS: {} };
});

const file = fakeFile({
  id: "vf-fake-many",
  name: "many-fake.pdf",
  path: "/fake/root/many-fake.pdf",
  kind: "pdf",
  mediaType: "application/pdf",
});

function fakeDoc(pages: number, heightOf: (n: number) => number = () => 800) {
  const asked: number[] = [];
  const page = vi.fn(async (n: number): Promise<PdfPage> => {
    asked.push(n);
    return {
      width: 600,
      height: heightOf(n),
      render: () => ({ promise: Promise.resolve(), cancel: () => {} }),
      text: async () => "fake",
      textLayer: async () => {},
    };
  });
  const doc: PdfDoc = { pages, page, destroy: () => {} };
  return { doc, asked };
}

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

const mountedPages = () =>
  [...document.querySelectorAll<HTMLElement>(".pdf-page")].map((b) => Number(b.dataset.page));

test("a document with very many pages mounts and fetches only the pages near the view", async () => {
  const { doc, asked } = fakeDoc(20_000);
  vi.mocked(library.openPdf).mockResolvedValueOnce(doc);
  render(<PdfView {...viewProps(file)} />);
  await screen.findByText(/of 20000/);
  await waitFor(() => expect(mountedPages()).toEqual([1, 2, 3]));
  expect(new Set(asked)).toEqual(new Set([1, 2, 3]));

  const scroller = screen.getByRole("region", { name: file.name });
  Object.defineProperty(scroller, "scrollHeight", { configurable: true, value: 1e9 });
  // Fit width at 800 px makes a 600 × 800 page 1024 px tall, plus the 12 px gap.
  scroller.scrollTop = 9_999 * 1036;
  fireEvent.scroll(scroller);
  await waitFor(() =>
    expect(mountedPages()).toEqual([9_997, 9_998, 9_999, 10_000, 10_001, 10_002]),
  );
  expect((screen.getByRole("textbox", { name: "Page" }) as HTMLInputElement).value).toBe("10000");
  expect(new Set(asked).size).toBeLessThanOrEqual(9);
});

test("a page taller than the first keeps the pages after it in place", async () => {
  const { doc } = fakeDoc(50, (n) => (n === 2 ? 1600 : 800));
  vi.mocked(library.openPdf).mockResolvedValueOnce(doc);
  render(<PdfView {...viewProps(file)} />);
  await waitFor(() => expect(mountedPages()).toEqual([1, 2, 3]));
  const second = () => document.querySelector<HTMLElement>('.pdf-page[data-page="2"]');
  await waitFor(() => expect(second()?.style.height).toBe("2048px"));
  const scroller = screen.getByRole("region", { name: file.name });
  // Page 2 is 2048 px tall, so page 10 starts 9 × 1036 + 1024 px below the first page.
  scroller.scrollTop = 9 * 1036 + 1024;
  await act(async () => {
    fireEvent.scroll(scroller);
  });
  await waitFor(() =>
    expect((screen.getByRole("textbox", { name: "Page" }) as HTMLInputElement).value).toBe("10"),
  );
});

const laidOut = () =>
  [...document.querySelectorAll<HTMLElement>(".pdf-pages > *")].reduce(
    (sum, el) => sum + Number.parseFloat(el.style.height || "0") + 12,
    0,
  );

test("a document taller than the layout limit keeps its scroll height under it", async () => {
  const { doc } = fakeDoc(100_000);
  vi.mocked(library.openPdf).mockResolvedValueOnce(doc);
  render(<PdfView {...viewProps(file)} />);
  await waitFor(() => expect(mountedPages()).toEqual([1, 2, 3]));
  expect(laidOut()).toBeLessThanOrEqual(16_000_000);

  const field = screen.getByRole("textbox", { name: "Page" }) as HTMLInputElement;
  fireEvent.change(field, { target: { value: "90000" } });
  fireEvent.keyDown(field, { key: "Enter" });
  await waitFor(() => expect(mountedPages()).toContain(90_000));
  expect(laidOut()).toBeLessThanOrEqual(16_000_000);
  const scroller = screen.getByRole("region", { name: file.name });
  const box = document.querySelector<HTMLElement>('.pdf-page[data-page="90000"]');
  const above = [...document.querySelectorAll<HTMLElement>(".pdf-pages > *")];
  const top = above
    .slice(0, above.indexOf(box as HTMLElement))
    .reduce((sum, el) => sum + Number.parseFloat(el.style.height || "0") + 12, 0);
  expect(scroller.scrollTop).toBe(top);

  scroller.scrollTop += 5 * 1036;
  await act(async () => {
    fireEvent.scroll(scroller);
  });
  await waitFor(() => expect(field.value).toBe("90005"));
});

test("scrolling to the end of the window moves it on, keeping the shown page", async () => {
  const { doc } = fakeDoc(100_000);
  vi.mocked(library.openPdf).mockResolvedValueOnce(doc);
  render(<PdfView {...viewProps(file)} />);
  await waitFor(() => expect(mountedPages()).toEqual([1, 2, 3]));
  const scroller = screen.getByRole("region", { name: file.name });
  Object.defineProperty(scroller, "scrollHeight", { configurable: true, value: 16_000_000 });
  const field = screen.getByRole("textbox", { name: "Page" }) as HTMLInputElement;
  scroller.scrollTop = 14_999 * 1036;
  await act(async () => {
    fireEvent.scroll(scroller);
  });
  await waitFor(() => expect(field.value).toBe("15000"));
  expect(scroller.scrollTop).toBeLessThan(14_999 * 1036);
  expect(mountedPages()).toContain(15_000);
  expect(laidOut()).toBeLessThanOrEqual(16_000_000);
  scroller.scrollTop += 400 * 1036;
  await act(async () => {
    fireEvent.scroll(scroller);
  });
  await waitFor(() => expect(field.value).toBe("15400"));
  scroller.scrollTop += 200 * 1036;
  await act(async () => {
    fireEvent.scroll(scroller);
  });
  await waitFor(() => expect(field.value).toBe("15600"));
  expect(mountedPages()).toContain(15_600);
});
