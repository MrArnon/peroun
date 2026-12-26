import { cleanup, fireEvent, render, screen, waitFor } from "@testing-library/react";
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
  id: "vf-fake-find",
  name: "find-fake.pdf",
  path: "/fake/root/find-fake.pdf",
  kind: "pdf",
  mediaType: "application/pdf",
});

const page: PdfPage = {
  width: 600,
  height: 800,
  render: () => ({ promise: Promise.resolve(), cancel: () => {} }),
  text: async () => "fake",
  textLayer: async () => {},
};
const doc: PdfDoc = { pages: 2, page: async () => page, destroy: () => {} };

let restoreLayout: () => void;

beforeEach(() => {
  vi.spyOn(navigator, "platform", "get").mockReturnValue("MacIntel");
  vi.mocked(viewerApi.viewerBytes).mockReset().mockResolvedValue(fakeBytes());
  vi.mocked(api.viewerOpenDefault).mockReset().mockResolvedValue(undefined);
  vi.mocked(library.openPdf).mockReset().mockResolvedValue(doc);
  restoreLayout = stubLayout();
  stubObservers();
});

afterEach(() => {
  cleanup();
  restoreLayout();
  vi.unstubAllGlobals();
  vi.restoreAllMocks();
});

const field = () => screen.getByRole("searchbox", { name: "Find in PDF" });

test("the toolbar Find button opens find and closing it gives focus back to the pages", async () => {
  render(<PdfView {...viewProps(file)} />);
  const find = await screen.findByRole("button", { name: "Find" });
  await waitFor(() => expect(find).toBeEnabled());
  fireEvent.click(find);
  await waitFor(() => expect(field()).toHaveFocus());
  fireEvent.keyDown(field(), { key: "Escape", code: "Escape" });
  expect(screen.getByRole("region", { name: file.name })).toHaveFocus();

  fireEvent.click(screen.getByRole("button", { name: "Find" }));
  await waitFor(() => expect(field()).toHaveFocus());
  fireEvent.click(screen.getByRole("button", { name: "Done" }));
  expect(screen.getByRole("region", { name: file.name })).toHaveFocus();
});

test("the find key works by key position on a non-Latin layout", async () => {
  render(<PdfView {...viewProps(file)} />);
  const pages = await screen.findByRole("region", { name: file.name });
  await waitFor(() => expect(document.querySelector(".pdf-page")).not.toBeNull());
  fireEvent.keyDown(pages, { key: "а", code: "KeyF", metaKey: true });
  await waitFor(() => expect(field()).toHaveFocus());
});

test("a refused open in the default app says why", async () => {
  vi.mocked(library.openPdf).mockReset().mockRejectedValue(new Error("fake broken pdf"));
  vi.mocked(api.viewerOpenDefault).mockRejectedValue("No app opens this file");
  render(<PdfView {...viewProps(file)} />);
  fireEvent.click(await screen.findByRole("button", { name: "Open in default app" }));
  expect(await screen.findByText("No app opens this file")).toBeInTheDocument();
});
