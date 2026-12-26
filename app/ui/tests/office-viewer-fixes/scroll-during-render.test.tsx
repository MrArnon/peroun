import { act, cleanup, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import DocxView from "../../src/viewer/office/DocxView";
import { renderDocx } from "../../src/viewer/office/docxLibrary";
import { viewerBytes } from "../../src/viewer/viewerApi";
import { allElements, docxFile, PAGE_HTML, viewProps } from "../office-viewer/helpers";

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

// A layout model like a webview's: a pages body that holds a page is 2,000 px tall and a
// detached or empty one is 0; the scroller is 800 px wide and 500 px tall and clamps its offset.
const VIEW = 500;
const PAGES = 2_000;
const offsets = new Map<Element, number>();
const restores: (() => void)[] = [];
const observers = new Set<FakeResizeObserver>();

class FakeResizeObserver {
  targets = new Set<Element>();
  constructor(private readonly callback: ResizeObserverCallback) {
    observers.add(this);
  }
  observe(target: Element) {
    this.targets.add(target);
  }
  unobserve(target: Element) {
    this.targets.delete(target);
  }
  disconnect() {
    observers.delete(this);
  }
  fire() {
    const entries = [...this.targets].map((target) => ({ target }) as ResizeObserverEntry);
    this.callback(entries, this as unknown as ResizeObserver);
  }
}

const fireResizes = () =>
  act(() => {
    for (const o of [...observers]) o.fire();
  });

const holdsPage = (el: Element) => el.isConnected && el.querySelector("section.docx") !== null;

function scroller(container: HTMLElement): HTMLElement {
  const el = container.querySelector<HTMLElement>(".office-pages");
  if (!el) throw new Error("no scroller");
  return el;
}

function shadowPages(container: HTMLElement): Element | undefined {
  const host = allElements(container).find((el) => el.shadowRoot);
  return host?.shadowRoot?.querySelector(".pages") ?? undefined;
}

function contentHeight(el: Element): number {
  const sizer = el.querySelector("div")?.shadowRoot?.querySelector<HTMLElement>(".sizer");
  const explicit = sizer ? Number.parseFloat(sizer.style.height) : Number.NaN;
  if (!Number.isNaN(explicit)) return explicit;
  const body = el.querySelector("div")?.shadowRoot?.querySelector(".pages");
  return body && holdsPage(body) ? PAGES : 0;
}

const maxTop = (el: Element) => Math.max(0, contentHeight(el) + 2 * 16 - VIEW);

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
  observers.clear();
  vi.stubGlobal("ResizeObserver", FakeResizeObserver);
  const isScroller = (el: Element) => el.classList.contains("office-pages");
  override(Element.prototype, "scrollTop", {
    get(this: Element) {
      return isScroller(this) ? Math.min(offsets.get(this) ?? 0, maxTop(this)) : 0;
    },
    set(this: Element, value: number) {
      offsets.set(this, Math.max(0, Math.min(value, maxTop(this))));
    },
  });
  override(Element.prototype, "scrollHeight", {
    get(this: Element) {
      return isScroller(this) ? Math.max(VIEW, contentHeight(this) + 2 * 16) : 0;
    },
  });
  override(Element.prototype, "clientWidth", {
    get(this: Element) {
      return isScroller(this) ? 800 : 0;
    },
  });
  override(HTMLElement.prototype, "offsetHeight", {
    get(this: HTMLElement) {
      return this.classList.contains("pages") && holdsPage(this) ? PAGES : 0;
    },
  });
  override(HTMLElement.prototype, "offsetWidth", {
    get(this: HTMLElement) {
      return this.matches("section.docx") && this.isConnected ? 800 : 0;
    },
  });
  vi.mocked(viewerBytes).mockReset().mockResolvedValue(new ArrayBuffer(16));
  vi.mocked(renderDocx).mockReset();
});

afterEach(() => {
  cleanup();
  vi.unstubAllGlobals();
  for (const restore of restores.splice(0).reverse()) restore();
});

async function shownAndScrolled() {
  let finish: () => void = () => {};
  vi.mocked(renderDocx)
    .mockImplementationOnce(async (_bytes, body) => {
      body.innerHTML = PAGE_HTML;
    })
    .mockImplementationOnce(async (_bytes, body) => {
      await new Promise<void>((resolve) => {
        finish = resolve;
      });
      body.innerHTML = PAGE_HTML;
    });
  const view = render(<DocxView {...viewProps(docxFile)} />);
  await waitFor(() => expect(holdsPage(shadowPages(view.container) as Element)).toBe(true));
  const el = scroller(view.container);
  await waitFor(() => expect(maxTop(el)).toBeGreaterThan(600));
  el.scrollTop = 600;
  expect(el.scrollTop).toBe(600);
  view.rerender(<DocxView {...viewProps(docxFile, 1)} />);
  await waitFor(() => expect(renderDocx).toHaveBeenCalledTimes(2));
  return { view, el, finish: () => act(async () => finish()) };
}

test("a_detached_body_reporting_no_size_keeps_the_offset_for_the_reload", async () => {
  const { el, finish } = await shownAndScrolled();
  await fireResizes();
  await finish();
  await fireResizes();
  await waitFor(() => expect(el.scrollTop).toBe(600));
});

test("a_zoom_click_during_a_render_keeps_the_offset_for_the_reload", async () => {
  const { el, finish } = await shownAndScrolled();
  fireEvent.click(screen.getByRole("button", { name: "100%" }));
  fireEvent.click(screen.getByRole("button", { name: "Fit width" }));
  await finish();
  await waitFor(() => expect(el.scrollTop).toBe(600));
});
