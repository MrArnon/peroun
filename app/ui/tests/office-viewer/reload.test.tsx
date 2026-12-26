import { act, cleanup, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import DocxView from "../../src/viewer/office/DocxView";
import { renderDocx } from "../../src/viewer/office/docxLibrary";
import PptxView from "../../src/viewer/office/PptxView";
import { slidesRead, viewerBytes } from "../../src/viewer/viewerApi";
import {
  allElements,
  composedParent,
  deck,
  docxFile,
  fakeRender,
  notesShown,
  notesToggle,
  pptxFile,
  slide,
  viewProps,
} from "./helpers";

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

// A small scroll model: an element holding a page or a slide card scrolls 2,000 px in a 500 px
// view, and, as in a browser, its offset is clamped (with a scroll event) once its content goes.
const offsets = new Map<Element, number>();
const VIEW = 500;
const CONTENT = 2_500;

function pages(): Element[] {
  const out: Element[] = [...document.querySelectorAll("article")];
  for (const el of allElements(document.body)) {
    if (el.shadowRoot) out.push(...el.shadowRoot.querySelectorAll("section.docx, article"));
  }
  return out;
}

function holdsContent(el: Element): boolean {
  return pages().some((page) => {
    for (let at: Element | null = page; at; at = composedParent(at)) if (at === el) return true;
    return false;
  });
}

const maxTop = (el: Element) => (el.isConnected && holdsContent(el) ? CONTENT - VIEW : 0);
const scrolled = (el: Element) => setTimeout(() => el.dispatchEvent(new Event("scroll")), 0);

function setTop(el: Element, value: number) {
  const next = Math.max(0, Math.min(value, maxTop(el)));
  if (next !== (offsets.get(el) ?? 0)) scrolled(el);
  offsets.set(el, next);
}

function clampAll() {
  for (const [el, value] of offsets) if (value > maxTop(el)) setTop(el, value);
}

const restores: (() => void)[] = [];

function override(proto: object, key: string, descriptor: PropertyDescriptor) {
  const own = Object.getOwnPropertyDescriptor(proto, key);
  Object.defineProperty(proto, key, { configurable: true, ...descriptor });
  restores.push(() => {
    if (own) Object.defineProperty(proto, key, own);
    else delete (proto as Record<string, unknown>)[key];
  });
}

beforeEach(() => {
  offsets.clear();
  const proto = Element.prototype;
  override(proto, "scrollTop", {
    get(this: Element) {
      return Math.min(offsets.get(this) ?? 0, maxTop(this));
    },
    set(this: Element, value: number) {
      setTop(this, value);
    },
  });
  override(proto, "scrollHeight", {
    get(this: Element) {
      return this.isConnected && holdsContent(this) ? CONTENT : VIEW;
    },
  });
  override(proto, "clientHeight", { get: () => VIEW });
  function scrollToTop(this: Element, a?: number | ScrollToOptions, b?: number) {
    const top = typeof a === "object" ? a.top : b;
    if (typeof top === "number") setTop(this, top);
  }
  override(proto, "scrollTo", { value: scrollToTop, writable: true });
  override(proto, "scroll", { value: scrollToTop, writable: true });

  const observer = new MutationObserver(clampAll);
  observer.observe(document.body, { childList: true, subtree: true });
  const attach = proto.attachShadow;
  override(proto, "attachShadow", {
    writable: true,
    value(this: Element, init: ShadowRootInit) {
      const root = attach.call(this, init);
      observer.observe(root, { childList: true, subtree: true });
      return root;
    },
  });
  restores.push(() => observer.disconnect());

  vi.mocked(viewerBytes).mockReset().mockResolvedValue(new ArrayBuffer(16));
  vi.mocked(renderDocx).mockReset().mockImplementation(fakeRender);
  vi.mocked(slidesRead).mockReset();
});

afterEach(() => {
  cleanup();
  for (const restore of restores.splice(0).reverse()) restore();
});

const settle = () => act(() => new Promise((resolve) => setTimeout(resolve, 20)));

function scrollAll(container: HTMLElement, top: number) {
  for (const el of allElements(container)) {
    if (holdsContent(el)) {
      el.scrollTop = top;
      fireEvent.scroll(el);
    }
  }
}

const anyAt = (container: HTMLElement, top: number) =>
  allElements(container).some((el) => el.isConnected && el.scrollTop === top);

const threeSlides = () => deck([1, 2, 3].map((n) => slide(n, { notes: `Fake notes ${n}` })));

test("reload_keeps_the_scroll_offset", async () => {
  const docx = render(<DocxView {...viewProps(docxFile)} />);
  await waitFor(() => expect(holdsContent(docx.container)).toBe(true));
  await settle();
  scrollAll(docx.container, 600);
  await settle();
  expect(anyAt(docx.container, 600)).toBe(true);
  docx.rerender(<DocxView {...viewProps(docxFile, 1)} />);
  await waitFor(() => expect(renderDocx).toHaveBeenCalledTimes(2));
  expect(viewerBytes).toHaveBeenCalledTimes(2);
  await waitFor(() => expect(anyAt(docx.container, 600)).toBe(true));
  docx.unmount();

  vi.mocked(slidesRead).mockImplementation(async () => threeSlides());
  const pptx = render(<PptxView {...viewProps(pptxFile)} />);
  await screen.findAllByRole("article");
  fireEvent.click(notesToggle(screen.getByRole("article", { name: "Slide 2" })));
  await settle();
  scrollAll(pptx.container, 300);
  await settle();
  pptx.rerender(<PptxView {...viewProps(pptxFile, 1)} />);
  await waitFor(() => expect(slidesRead).toHaveBeenCalledTimes(2));
  await waitFor(() => {
    expect(anyAt(pptx.container, 300)).toBe(true);
    const card = (n: number) => screen.getByRole("article", { name: `Slide ${n}` });
    expect(notesShown(card(2), "Fake notes 2")).toBe(true);
    expect(notesShown(card(1), "Fake notes 1")).toBe(false);
    expect(notesShown(card(3), "Fake notes 3")).toBe(false);
  });
});
