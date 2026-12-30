import { act } from "@testing-library/react";
import { vi } from "vitest";

// Every element reports the width of the chat view; a hidden tab reports 0.
export const size = { width: 800, height: 600 };

const rect = (w: number, h: number) =>
  ({
    x: 0,
    y: 0,
    top: 0,
    left: 0,
    right: w,
    bottom: h,
    width: w,
    height: h,
    toJSON: () => ({}),
  }) as DOMRect;

export class FakeResizeObserver {
  static all: FakeResizeObserver[] = [];
  readonly targets = new Set<Element>();
  constructor(private readonly callback: ResizeObserverCallback) {
    FakeResizeObserver.all.push(this);
  }
  observe(target: Element) {
    this.targets.add(target);
    this.fire([target]);
  }
  unobserve(target: Element) {
    this.targets.delete(target);
  }
  disconnect() {
    this.targets.clear();
  }
  fire(targets: Element[] = [...this.targets]) {
    const entries = targets.map((target) => {
      const box = rect(size.width, size.width === 0 ? 0 : size.height);
      const boxSize = [{ inlineSize: box.width, blockSize: box.height }];
      return { target, contentRect: box, contentBoxSize: boxSize, borderBoxSize: boxSize };
    });
    if (entries.length > 0)
      this.callback(entries as unknown as ResizeObserverEntry[], this as unknown as ResizeObserver);
  }
}

export const observed = () => FakeResizeObserver.all.flatMap((o) => [...o.targets]);

export function resizeTo(width: number) {
  size.width = width;
  act(() => {
    for (const o of [...FakeResizeObserver.all]) o.fire();
  });
}

// The box's content height: nothing while hidden, one row when empty, more rows when narrow.
export const contentHeight = (value: string, width: number) => {
  if (width === 0) return 0;
  if (value === "") return 24;
  return width >= 300 ? 48 : 96;
};

type Saved = { target: object; key: string; desc: PropertyDescriptor | undefined };
const saved: Saved[] = [];

function override(target: object, key: string, desc: PropertyDescriptor) {
  saved.push({ target, key, desc: Object.getOwnPropertyDescriptor(target, key) });
  Object.defineProperty(target, key, { configurable: true, ...desc });
}

export function installLayout(width = 800) {
  size.width = width;
  FakeResizeObserver.all = [];
  vi.stubGlobal("ResizeObserver", FakeResizeObserver);
  const proto = HTMLElement.prototype;
  override(proto, "getBoundingClientRect", {
    value: () => rect(size.width, size.width === 0 ? 0 : size.height),
  });
  for (const key of ["clientWidth", "offsetWidth", "scrollWidth"]) {
    override(proto, key, { get: () => size.width });
  }
  override(HTMLTextAreaElement.prototype, "scrollHeight", {
    get(this: HTMLTextAreaElement) {
      return contentHeight(this.value, size.width);
    },
  });
}

export function restoreLayout() {
  for (const { target, key, desc } of saved.splice(0).reverse()) {
    if (desc) Object.defineProperty(target, key, desc);
    else delete (target as Record<string, unknown>)[key];
  }
  vi.unstubAllGlobals();
  FakeResizeObserver.all = [];
}

export const models = (current = "big", effort: string | null = "high") => ({
  kind: "models",
  models: [
    { value: "big", displayName: "Big", description: "", effortLevels: ["low", "high"] },
    { value: "small", displayName: "Small", description: "", effortLevels: ["low", "high"] },
  ],
  current,
  effort,
});
