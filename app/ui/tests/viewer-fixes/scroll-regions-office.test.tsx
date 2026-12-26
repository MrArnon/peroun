import { cleanup, render, screen } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import DocxView from "../../src/viewer/office/DocxView";
import { renderDocx } from "../../src/viewer/office/docxLibrary";
import PptxView from "../../src/viewer/office/PptxView";
import { slidesRead, viewerBytes } from "../../src/viewer/viewerApi";
import { deck, docxFile, fakeRender, pptxFile, slide, viewProps } from "../office-viewer/helpers";

vi.mock("../../src/viewer/viewerApi", async (importOriginal) => ({
  ...(await importOriginal<typeof import("../../src/viewer/viewerApi")>()),
  viewerBytes: vi.fn(),
  slidesRead: vi.fn(),
}));
vi.mock("../../src/api", async (importOriginal) => ({
  ...(await importOriginal<typeof import("../../src/api")>()),
  viewerOpenDefault: vi.fn(),
}));
vi.mock("../../src/viewer/office/docxLibrary", async (importOriginal) => ({
  ...(await importOriginal<typeof import("../../src/viewer/office/docxLibrary")>()),
  renderDocx: vi.fn(),
}));

class FakeResizeObserver {
  observe() {}
  unobserve() {}
  disconnect() {}
}

beforeEach(() => {
  vi.mocked(viewerBytes).mockReset().mockResolvedValue(new ArrayBuffer(16));
  vi.mocked(renderDocx).mockReset().mockImplementation(fakeRender);
  vi.mocked(slidesRead)
    .mockReset()
    .mockResolvedValue(deck([slide(1), slide(2)]));
  if (typeof globalThis.ResizeObserver === "undefined") {
    vi.stubGlobal("ResizeObserver", FakeResizeObserver);
  }
});

afterEach(() => {
  cleanup();
  vi.unstubAllGlobals();
});

test("the document pages are a named region that takes focus", async () => {
  render(<DocxView {...viewProps(docxFile)} />);
  const pages = await screen.findByRole("region", { name: docxFile.name });
  expect(pages.tabIndex).toBe(0);
});

test("the slide outline is a named region that takes focus", async () => {
  render(<PptxView {...viewProps(pptxFile)} />);
  await screen.findAllByRole("article");
  expect(screen.getByRole("region", { name: pptxFile.name }).tabIndex).toBe(0);
});
