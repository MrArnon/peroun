import { act, cleanup, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import * as api from "../../src/api";
import type { PdfDoc, PdfPage } from "../../src/viewer/pdf/library";
import * as library from "../../src/viewer/pdf/library";
import PdfView from "../../src/viewer/pdf/PdfView";
import * as viewerApi from "../../src/viewer/viewerApi";
import {
  fakeBytes,
  stubLayout,
  stubObservers,
  viewProps,
  watchedBoxes,
} from "../media-viewer/helpers";
import {
  clickItem,
  type Dest,
  expectPage,
  focusTree,
  item,
  node,
  type OutlineDoc,
  openOutline,
  outlineDoc,
  outlineFile,
  press,
  ref,
} from "./helpers";

vi.mock("../../src/api");
vi.mock("../../src/viewer/viewerApi");
vi.mock("../../src/viewer/pdf/library", () => {
  class PdfPasswordError extends Error {}
  return { openPdf: vi.fn(), PdfPasswordError, PDF_OPTIONS: {} };
});

const LINK = "https://fake.example.invalid/outline";
const WIDTH_KEY = "peroun.pdfOutlineWidth";

let restoreLayout: () => void;

beforeEach(() => {
  vi.spyOn(navigator, "platform", "get").mockReturnValue("MacIntel");
  vi.mocked(viewerApi.viewerBytes).mockReset().mockResolvedValue(fakeBytes());
  vi.mocked(api.viewerOpenDefault).mockReset().mockResolvedValue(undefined);
  vi.mocked(library.openPdf).mockReset();
  sessionStorage.clear();
  restoreLayout = stubLayout();
  stubObservers();
});

afterEach(() => {
  cleanup();
  restoreLayout();
  sessionStorage.clear();
  vi.unstubAllGlobals();
  vi.restoreAllMocks();
});

async function show(doc: OutlineDoc) {
  vi.mocked(library.openPdf).mockResolvedValueOnce(doc as unknown as PdfDoc);
  const view = render(<PdfView {...viewProps(outlineFile)} />);
  await waitFor(() => expect(watchedBoxes()).toHaveLength(Math.min(doc.pages, 3)));
  await waitFor(() => expect(doc.getOutline).toHaveBeenCalled());
  await expectPage(1, doc.pages);
  return view;
}

const sample = () => [
  node("Alpha fake", [ref(1), { name: "Fit" }]),
  node(
    "Beta fake",
    [ref(2), { name: "Fit" }],
    [node("Beta child fake", [ref(3), { name: "Fit" }])],
  ),
  node("Link fake", null, [], { url: LINK }),
];

const resizer = () => screen.getByRole("separator", { name: "Resize outline" });

test("an open parent is named by its own title", async () => {
  await show(outlineDoc(3, sample()));
  await openOutline();
  clickItem(item("Beta fake") as Element);
  focusTree();
  while (document.activeElement !== item("Beta fake")) await press("ArrowDown");
  await press("ArrowRight");
  const beta = item("Beta fake") as Element;
  expect(beta).toHaveAttribute("aria-expanded", "true");
  expect(screen.getByRole("treeitem", { name: "Beta fake" })).toBe(beta);
});

test("an external item tells its address without a pointer and not by colour alone", async () => {
  await show(outlineDoc(3, sample()));
  await openOutline();
  const link = item("Link fake") as Element;
  expect(link.getAttribute("aria-description")).toContain(LINK);
  expect(link).toHaveAttribute("title", LINK);
  const cue = link.querySelector('.pdf-outline-row [aria-hidden="true"]:not(.pdf-outline-twist)');
  expect(cue?.textContent?.trim()).toBeTruthy();
  expect(item("Alpha fake")?.hasAttribute("aria-description")).toBe(false);
});

test("Escape in the outline returns focus to the pages", async () => {
  await show(outlineDoc(3, sample()));
  await openOutline();
  focusTree();
  expect(document.activeElement?.getAttribute("role")).toBe("treeitem");
  await press("Escape");
  expect(document.activeElement?.classList.contains("pdf-scroller")).toBe(true);
});

// The test DOM has no pointer events, so they are mouse events with a pointer id.
class FakePointerEvent extends MouseEvent {
  pointerId: number;
  constructor(type: string, init: PointerEventInit = {}) {
    super(type, init);
    this.pointerId = init.pointerId ?? 0;
  }
}

test("the outline's width moves by keys and drag, within bounds, and is kept per window", async () => {
  vi.stubGlobal("PointerEvent", FakePointerEvent);
  const view = await show(outlineDoc(3, sample()));
  await openOutline();
  const start = Number(resizer().getAttribute("aria-valuenow"));
  expect(start).toBeGreaterThanOrEqual(160);
  expect(start).toBeLessThanOrEqual(480);

  await act(async () => {
    fireEvent.keyDown(resizer(), { key: "End" });
  });
  expect(resizer()).toHaveAttribute("aria-valuenow", "480");
  await act(async () => {
    fireEvent.keyDown(resizer(), { key: "ArrowRight" });
  });
  expect(resizer()).toHaveAttribute("aria-valuenow", "480");

  await act(async () => {
    fireEvent.pointerDown(resizer(), { button: 0, clientX: 500, pointerId: 1 });
    fireEvent.pointerMove(resizer(), { clientX: 200, pointerId: 1 });
    fireEvent.pointerUp(resizer(), { pointerId: 1 });
  });
  expect(resizer()).toHaveAttribute("aria-valuenow", "180");
  expect(sessionStorage.getItem(WIDTH_KEY)).toBe("180");

  view.unmount();
  await show(outlineDoc(3, sample()));
  await openOutline();
  expect(resizer()).toHaveAttribute("aria-valuenow", "180");
});

test("an XYZ place goes through the page's own mapping", async () => {
  const named: Record<string, Dest> = { "xyz-fake": [ref(2), { name: "XYZ" }, 72, 200, null] };
  const doc = outlineDoc(3, [node("Place fake", "xyz-fake")], named);
  const yOf = vi.fn((_x: number, _y: number) => 123);
  const plain = doc.page;
  doc.page = vi.fn(async (n: number) => ({ ...(await plain(n)), yOf }) as PdfPage);
  await show(doc);
  await openOutline();
  clickItem(item("Place fake") as Element);
  await waitFor(() => expect(yOf).toHaveBeenCalledWith(72, 200));
  await expectPage(2, 3);
});
