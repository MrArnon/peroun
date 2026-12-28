// Registers the virtual list mock before the slide view loads react-virtuoso.
import "../helpers/virtuoso";
// @ts-expect-error the UI's types leave out Node.js
import { readFileSync } from "node:fs";
// @ts-expect-error the UI's types leave out Node.js
import { fileURLToPath } from "node:url";
import { render, screen } from "@testing-library/react";
import { vi } from "vitest";
import type { SlideDeck, SlideLayoutDeck } from "../../src/api";
import PptxView from "../../src/viewer/office/PptxView";
import { slidesLayout, slidesMedia, slidesRead } from "../../src/viewer/viewerApi";
import { deck, pptxFile, slide, viewProps } from "../office-viewer/helpers";

export { notesShown, notesToggle, pptxFile } from "../office-viewer/helpers";

const fixtures: string = fileURLToPath(
  import.meta.url.replace(/app\/ui\/tests\/slides-viewer\/[^/]+$/, "fixtures/viewers-4b/slides/"),
);

export function layoutFixture(
  name: "rho-layout" | "sigma-shapes" | "tau-content",
): SlideLayoutDeck {
  return JSON.parse(readFileSync(`${fixtures}${name}.layout.json`, "utf8")) as SlideLayoutDeck;
}

// The outline Plan 4 reads; its titles differ from the drawn text so the two can be told apart.
export const outlineOf = (layout: SlideLayoutDeck): SlideDeck =>
  deck(
    layout.slides.map((s) =>
      slide(s.number, {
        hidden: s.hidden,
        title: `Fake outline title ${s.number}`,
        notes: s.notes,
      }),
    ),
  );

export const FAILED_LINE = "Slides could not be drawn; showing the outline";

export function serve(layout: SlideLayoutDeck | Error, outline?: SlideDeck) {
  const fallback = layout instanceof Error ? deck([slide(1)]) : outlineOf(layout);
  vi.mocked(slidesRead).mockResolvedValue(outline ?? fallback);
  if (layout instanceof Error) vi.mocked(slidesLayout).mockRejectedValue(layout);
  else vi.mocked(slidesLayout).mockResolvedValue(layout);
}

export function mount(layout: SlideLayoutDeck | Error, outline?: SlideDeck) {
  serve(layout, outline);
  return render(<PptxView {...viewProps(pptxFile)} />);
}

export const card = (n: number) => screen.getByRole("article", { name: `Slide ${n}` });
export const findCard = (n: number) => screen.findByRole("article", { name: `Slide ${n}` });

export const toggle = (name: "Slides" | "Outline") => screen.getByRole("button", { name });

export const control = (name: string) =>
  screen.queryByRole("button", { name }) ?? screen.getByRole("radio", { name });

export const EMPTY_MEDIA = new Uint8Array([0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a]).buffer;

export function resetCore() {
  vi.mocked(slidesRead).mockReset();
  vi.mocked(slidesLayout).mockReset();
  vi.mocked(slidesMedia).mockReset().mockResolvedValue(EMPTY_MEDIA);
}

function rect(w: number, h: number): DOMRect {
  const r = { x: 0, y: 0, left: 0, top: 0, width: w, height: h, right: w, bottom: h };
  return { ...r, toJSON: () => r } as DOMRect;
}

// Every element reports the view's size, whichever measure the view reads; every observed
// element is reported in view at once.
export function stubLayout(w: number, h: number): () => void {
  const proto = HTMLElement.prototype as unknown as Record<string, unknown>;
  const saved = new Map<string, PropertyDescriptor | undefined>();
  const sizes: Record<string, number> = {
    clientWidth: w,
    offsetWidth: w,
    clientHeight: h,
    offsetHeight: h,
  };
  for (const [key, value] of Object.entries(sizes)) {
    saved.set(key, Object.getOwnPropertyDescriptor(proto, key));
    Object.defineProperty(proto, key, { configurable: true, get: () => value });
  }
  const box = vi.spyOn(Element.prototype, "getBoundingClientRect").mockReturnValue(rect(w, h));
  class FakeResizeObserver {
    constructor(private readonly callback: ResizeObserverCallback) {}
    observe(target: Element) {
      const size = [{ inlineSize: w, blockSize: h }];
      const entry = { target, contentRect: rect(w, h), contentBoxSize: size, borderBoxSize: size };
      this.callback([entry as unknown as ResizeObserverEntry], this as unknown as ResizeObserver);
    }
    unobserve() {}
    disconnect() {}
  }
  class FakeIntersectionObserver {
    readonly root = null;
    readonly rootMargin = "0px";
    readonly thresholds = [0];
    constructor(private readonly callback: IntersectionObserverCallback) {}
    observe(target: Element) {
      const entry = {
        target,
        isIntersecting: true,
        intersectionRatio: 1,
        boundingClientRect: rect(w, h),
        intersectionRect: rect(w, h),
        rootBounds: rect(w, h),
        time: 1,
      } as unknown as IntersectionObserverEntry;
      queueMicrotask(() => this.callback([entry], this as unknown as IntersectionObserver));
    }
    unobserve() {}
    disconnect() {}
    takeRecords(): IntersectionObserverEntry[] {
      return [];
    }
  }
  vi.stubGlobal("ResizeObserver", FakeResizeObserver);
  vi.stubGlobal("IntersectionObserver", FakeIntersectionObserver);
  return () => {
    for (const [key, d] of saved) {
      if (d) Object.defineProperty(proto, key, d);
      else delete proto[key];
    }
    box.mockRestore();
    vi.unstubAllGlobals();
  };
}

export function stubBlobUrls() {
  const saved = {
    create: Object.getOwnPropertyDescriptor(URL, "createObjectURL"),
    revoke: Object.getOwnPropertyDescriptor(URL, "revokeObjectURL"),
  };
  let next = 0;
  const created: string[] = [];
  const create = vi.fn((_blob: Blob) => {
    next += 1;
    const url = `blob:fake-slide-${next}`;
    created.push(url);
    return url;
  });
  const revoke = vi.fn((_url: string) => {});
  Object.defineProperty(URL, "createObjectURL", {
    configurable: true,
    writable: true,
    value: create,
  });
  Object.defineProperty(URL, "revokeObjectURL", {
    configurable: true,
    writable: true,
    value: revoke,
  });
  return {
    created,
    create,
    revoke,
    restore() {
      for (const [key, d] of [
        ["createObjectURL", saved.create],
        ["revokeObjectURL", saved.revoke],
      ] as const) {
        if (d) Object.defineProperty(URL, key, d);
        else delete (URL as unknown as Record<string, unknown>)[key];
      }
    },
  };
}

export const px = (value: string): number => {
  const m = value.trim().match(/^(-?[\d.]+(?:e-?\d+)?)px$/);
  return m ? Number(m[1]) : Number.NaN;
};

// Colours as `#rrggbb`, whether the style keeps hex or turns it into rgb().
export function hex(value: string): string {
  const v = value.trim().toLowerCase();
  const m = v.match(/^rgba?\(\s*(\d+)\s*,\s*(\d+)\s*,\s*(\d+)/);
  if (!m) return v;
  return `#${[m[1], m[2], m[3]].map((n) => Number(n).toString(16).padStart(2, "0")).join("")}`;
}

const within = (el: Element, root: Element) => el !== root && root.contains(el);

// The element itself or its nearest ancestor below `root` whose inline style sets `prop`.
export function styled(el: Element, prop: string, root: Element): HTMLElement | null {
  for (let at: Element | null = el; at && within(at, root); at = at.parentElement) {
    if ((at as HTMLElement).style?.getPropertyValue(prop)) return at as HTMLElement;
  }
  return null;
}

// Elements below `root` whose inline background colour is `colour`.
export function filled(root: Element, colour: string): HTMLElement[] {
  return [...root.querySelectorAll<HTMLElement>("*")].filter(
    (el) => el.style.backgroundColor && hex(el.style.backgroundColor) === colour,
  );
}

// The placed shape holding `el`: its nearest element with an inline `left`.
export function shapeOf(el: Element, root: Element): HTMLElement {
  const shape = styled(el, "left", root);
  if (!shape) throw new Error("no placed element holds this one");
  return shape;
}

export type Place = { left: number; top: number; width: number; height: number };

// Where a placed element sits in its slide box: its offsets and those of every placed element
// around it inside `root` (a group may hold its children), with its own size.
export function placeOf(shape: HTMLElement, root: Element): Place {
  let left = 0;
  let top = 0;
  for (let at: Element | null = shape; at && within(at, root); at = at.parentElement) {
    const s = (at as HTMLElement).style;
    if (s?.left) left += px(s.left) || 0;
    if (s?.top) top += px(s.top) || 0;
  }
  return { left, top, width: px(shape.style.width), height: px(shape.style.height) };
}

export function expectPlace(actual: Place, expected: Place, tolerance = 0.5) {
  for (const key of ["left", "top", "width", "height"] as const) {
    const off = Math.abs(actual[key] - expected[key]);
    if (!(off <= tolerance)) {
      throw new Error(`${key}: ${actual[key]} is not ${expected[key]} (±${tolerance})`);
    }
  }
}

// The inline transforms from `inner` up to and including `shape`.
export function transformsOf(inner: Element, shape: HTMLElement): string {
  const parts: string[] = [];
  for (let at: Element | null = inner; at; at = at.parentElement) {
    const t = (at as HTMLElement).style?.transform;
    if (t) parts.push(t);
    if (at === shape) break;
  }
  return parts.join(" ");
}

// The slide box: an element of the deck's aspect ratio given in pixels, or by width and ratio.
export function slideBoxes(article: HTMLElement, ratio: number): Place[] {
  const out: Place[] = [];
  for (const el of article.querySelectorAll<HTMLElement>("*")) {
    const width = px(el.style.width);
    if (!(width > 0)) continue;
    let height = px(el.style.height);
    if (!(height > 0) && el.style.aspectRatio) {
      const [a, b] = el.style.aspectRatio.split("/").map((n) => Number(n.trim()));
      height = b ? width / (a / b) : width / a;
    }
    if (height > 0 && Math.abs(width / height - ratio) < 0.01) {
      out.push({ left: 0, top: 0, width, height });
    }
  }
  return out;
}
