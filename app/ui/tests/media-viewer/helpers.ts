import { act } from "@testing-library/react";
import { vi } from "vitest";
import type { ViewerFile } from "../../src/api";
import type { KindViewProps } from "../../src/viewer/types";

export const VIEW = { w: 800, h: 600 };

export function fakeFile(over: Partial<ViewerFile> = {}): ViewerFile {
  return {
    id: "vf-fake-1",
    path: "/fake/root/alpha.png",
    name: "alpha.png",
    kind: "image",
    bytes: 8,
    modifiedMs: 1_000,
    mediaType: "image/png",
    language: null,
    tooLarge: false,
    repo: null,
    relative: "alpha.png",
    quickLook: false,
    ...over,
  };
}

export function viewProps(file: ViewerFile, reloadKey = 0): KindViewProps {
  return {
    file,
    line: null,
    mode: "file",
    cwd: null,
    visible: true,
    reloadKey,
    openFile: vi.fn(),
  };
}

export function fakeBytes(n = 8): ArrayBuffer {
  return new Uint8Array(Array.from({ length: n }, (_, i) => i)).buffer;
}

export type BlobUrls = { blobs: Blob[]; revoke: ReturnType<typeof vi.fn>; restore(): void };

export function stubBlobUrls(): BlobUrls {
  const saved = {
    create: Object.getOwnPropertyDescriptor(URL, "createObjectURL"),
    revoke: Object.getOwnPropertyDescriptor(URL, "revokeObjectURL"),
  };
  const blobs: Blob[] = [];
  const create = vi.fn((blob: Blob) => {
    blobs.push(blob);
    return `blob:fake-origin/fake-${blobs.length}`;
  });
  const revoke = vi.fn();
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
    blobs,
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

const scrolls = new WeakMap<Element, { left: number; top: number }>();
const scrollOf = (el: Element) => scrolls.get(el) ?? { left: 0, top: 0 };
export const scrollIntoView = vi.fn<(this: Element, arg?: unknown) => void>();

function rect(x: number, y: number, w: number, h: number): DOMRect {
  const r = { x, y, left: x, top: y, width: w, height: h, right: x + w, bottom: y + h };
  return { ...r, toJSON: () => r } as DOMRect;
}

// Every element reports the view's size; scroll offsets are kept per element.
export function stubLayout(): () => void {
  const proto = HTMLElement.prototype as unknown as Record<string, unknown>;
  const eproto = Element.prototype as unknown as Record<string, unknown>;
  const savedH = new Map<string, PropertyDescriptor | undefined>();
  const savedE = new Map<string, PropertyDescriptor | undefined>();
  const defineOn = (
    target: Record<string, unknown>,
    saved: Map<string, PropertyDescriptor | undefined>,
    key: string,
    d: PropertyDescriptor,
  ) => {
    saved.set(key, Object.getOwnPropertyDescriptor(target, key));
    Object.defineProperty(target, key, { configurable: true, ...d });
  };
  for (const key of ["clientWidth", "offsetWidth"])
    defineOn(proto, savedH, key, { get: () => VIEW.w });
  for (const key of ["clientHeight", "offsetHeight"])
    defineOn(proto, savedH, key, { get: () => VIEW.h });
  for (const key of ["scrollWidth", "scrollHeight"])
    defineOn(proto, savedH, key, { get: () => 100_000 });
  defineOn(proto, savedH, "scrollLeft", {
    get(this: Element) {
      return scrollOf(this).left;
    },
    set(this: Element, v: number) {
      scrolls.set(this, { ...scrollOf(this), left: v });
    },
  });
  defineOn(proto, savedH, "scrollTop", {
    get(this: Element) {
      return scrollOf(this).top;
    },
    set(this: Element, v: number) {
      scrolls.set(this, { ...scrollOf(this), top: v });
    },
  });
  const scrollTo = function (this: Element, a?: unknown, b?: unknown) {
    const o = typeof a === "object" && a !== null ? (a as ScrollToOptions) : null;
    const left = o ? (o.left ?? scrollOf(this).left) : Number(a ?? 0);
    const top = o ? (o.top ?? scrollOf(this).top) : Number(b ?? 0);
    scrolls.set(this, { left, top });
  };
  const scrollBy = function (this: Element, a?: unknown, b?: unknown) {
    const o = typeof a === "object" && a !== null ? (a as ScrollToOptions) : null;
    const s = scrollOf(this);
    const dx = o ? (o.left ?? 0) : Number(a ?? 0);
    const dy = o ? (o.top ?? 0) : Number(b ?? 0);
    scrolls.set(this, { left: s.left + dx, top: s.top + dy });
  };
  defineOn(eproto, savedE, "scrollTo", { writable: true, value: scrollTo });
  defineOn(eproto, savedE, "scroll", { writable: true, value: scrollTo });
  defineOn(eproto, savedE, "scrollBy", { writable: true, value: scrollBy });
  defineOn(eproto, savedE, "scrollIntoView", { writable: true, value: scrollIntoView });
  defineOn(eproto, savedE, "getBoundingClientRect", {
    writable: true,
    value: () => rect(0, 0, VIEW.w, VIEW.h),
  });
  return () => {
    for (const [target, saved] of [
      [proto, savedH],
      [eproto, savedE],
    ] as const) {
      for (const [key, d] of saved) {
        if (d) Object.defineProperty(target, key, d);
        else delete target[key];
      }
    }
    scrollIntoView.mockReset();
  };
}

export class FakeResizeObserver {
  constructor(private readonly callback: ResizeObserverCallback) {}
  observe(target: Element) {
    const contentRect = rect(0, 0, VIEW.w, VIEW.h);
    const size = [{ inlineSize: VIEW.w, blockSize: VIEW.h }];
    const entry = { target, contentRect, contentBoxSize: size, borderBoxSize: size };
    this.callback([entry as unknown as ResizeObserverEntry], this as unknown as ResizeObserver);
  }
  unobserve() {}
  disconnect() {}
}

export class FakeIntersectionObserver {
  static all: FakeIntersectionObserver[] = [];
  readonly root: Element | Document | null;
  readonly rootMargin: string;
  readonly thresholds: number[] = [0];
  readonly targets = new Set<Element>();
  constructor(
    readonly callback: IntersectionObserverCallback,
    options: IntersectionObserverInit = {},
  ) {
    this.root = options.root ?? null;
    this.rootMargin = options.rootMargin ?? "0px";
    FakeIntersectionObserver.all.push(this);
  }
  observe(el: Element) {
    this.targets.add(el);
  }
  unobserve(el: Element) {
    this.targets.delete(el);
  }
  disconnect() {
    this.targets.clear();
  }
  takeRecords(): IntersectionObserverEntry[] {
    return [];
  }
}

export function stubObservers(): void {
  FakeIntersectionObserver.all = [];
  vi.stubGlobal("IntersectionObserver", FakeIntersectionObserver);
  vi.stubGlobal("ResizeObserver", FakeResizeObserver);
}

// The watched page boxes, in document order: page n is element n - 1.
export function watchedBoxes(): Element[] {
  const set = new Set<Element>();
  for (const o of FakeIntersectionObserver.all)
    for (const el of o.targets) if (el.isConnected) set.add(el);
  return [...set].sort((a, b) =>
    a.compareDocumentPosition(b) & Node.DOCUMENT_POSITION_FOLLOWING ? -1 : 1,
  );
}

// Near: in the view. Far: ten screens above it.
export async function trigger(el: Element, near: boolean): Promise<void> {
  const top = near ? 0 : -10 * VIEW.h;
  const entry = {
    target: el,
    isIntersecting: near,
    intersectionRatio: near ? 1 : 0,
    boundingClientRect: rect(0, top, VIEW.w, VIEW.h),
    intersectionRect: near ? rect(0, 0, VIEW.w, VIEW.h) : rect(0, 0, 0, 0),
    rootBounds: rect(0, 0, VIEW.w, VIEW.h),
    time: 1,
  } as unknown as IntersectionObserverEntry;
  await act(async () => {
    for (const o of [...FakeIntersectionObserver.all])
      if (o.targets.has(el)) o.callback([entry], o as unknown as IntersectionObserver);
  });
}
