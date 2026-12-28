import { afterEach, expect, test, vi } from "vitest";

vi.mock("../../src/viewer/viewerApi");

class FakeWorker {
  onmessage: unknown = null;
  onerror: unknown = null;
  postMessage() {}
  terminate() {}
  addEventListener() {}
  removeEventListener() {}
}

afterEach(() => {
  vi.unstubAllGlobals();
  vi.doUnmock("pdfjs-dist");
  vi.resetModules();
});

test("a page maps a place through its viewport, rotation and box included", async () => {
  // A page turned a quarter: the vertical place comes from the horizontal coordinate.
  const convertToViewportPoint = vi.fn((x: number, y: number) => [y, x + 10]);
  const getViewport = vi.fn(() => ({ width: 800, height: 600, convertToViewportPoint }));
  const doc = { numPages: 1, getPage: vi.fn(async () => ({ getViewport })) };
  const getDocument = vi.fn(() => ({ promise: Promise.resolve(doc), destroy: vi.fn() }));
  vi.resetModules();
  vi.doMock("pdfjs-dist", async (importOriginal) => ({
    ...((await importOriginal()) as object),
    getDocument,
  }));
  vi.stubGlobal("Worker", FakeWorker);
  const { openPdf } = await import("../../src/viewer/pdf/library");
  const pdf = await openPdf(new Uint8Array([0x25, 0x50, 0x44, 0x46]).buffer);
  const page = await pdf.page(1);
  expect(page.yOf?.(72, 200)).toBe(82);
  expect(convertToViewportPoint).toHaveBeenCalledWith(72, 200);
  expect(getViewport).toHaveBeenCalledWith({ scale: 1 });
});
