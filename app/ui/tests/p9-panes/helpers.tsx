import { fireEvent } from "@testing-library/react";
import { vi } from "vitest";

export const LAYOUT_KEY = "peroun.workspace.layout";
export const DIVIDER_PX = 4;

export const domRect = (left: number, width: number, height = 600): DOMRect =>
  ({
    x: left,
    y: 0,
    left,
    top: 0,
    right: left + width,
    bottom: height,
    width,
    height,
    toJSON: () => ({}),
  }) as DOMRect;

class FakePointerEvent extends MouseEvent {
  readonly pointerId: number;
  readonly pointerType: string;
  readonly isPrimary: boolean;
  constructor(type: string, init: PointerEventInit = {}) {
    super(type, init);
    this.pointerId = init.pointerId ?? 1;
    this.pointerType = init.pointerType ?? "mouse";
    this.isPrimary = init.isPrimary ?? true;
  }
}

export class FakeResizeObserver {
  static all: FakeResizeObserver[] = [];
  readonly targets = new Set<Element>();
  constructor(private readonly callback: ResizeObserverCallback) {
    FakeResizeObserver.all.push(this);
  }
  observe(target: Element) {
    this.targets.add(target);
    this.fire(target);
  }
  unobserve(target: Element) {
    this.targets.delete(target);
  }
  disconnect() {
    this.targets.clear();
  }
  fire(target: Element) {
    const box = target.getBoundingClientRect();
    const size = [{ inlineSize: box.width, blockSize: box.height }];
    const entry = { target, contentRect: box, contentBoxSize: size, borderBoxSize: size };
    this.callback([entry as unknown as ResizeObserverEntry], this as unknown as ResizeObserver);
  }
}

export function fireResizes(): void {
  for (const o of FakeResizeObserver.all) for (const t of [...o.targets]) o.fire(t);
}

const captureCalls = vi.fn();
const CAPTURE = ["setPointerCapture", "releasePointerCapture", "hasPointerCapture"] as const;
let savedCapture: Record<string, unknown> = {};

export function installPointerAndObserver(): typeof captureCalls {
  FakeResizeObserver.all = [];
  captureCalls.mockReset();
  vi.stubGlobal("PointerEvent", FakePointerEvent);
  vi.stubGlobal("ResizeObserver", FakeResizeObserver);
  const proto = Element.prototype as unknown as Record<string, unknown>;
  savedCapture = Object.fromEntries(CAPTURE.map((k) => [k, proto[k]]));
  proto.setPointerCapture = captureCalls;
  proto.releasePointerCapture = vi.fn();
  proto.hasPointerCapture = vi.fn(() => true);
  return captureCalls;
}

export function removePointerAndObserver(): void {
  vi.unstubAllGlobals();
  const proto = Element.prototype as unknown as Record<string, unknown>;
  for (const k of CAPTURE) {
    if (savedCapture[k] === undefined) delete proto[k];
    else proto[k] = savedCapture[k];
  }
}

export function drag(el: HTMLElement, fromX: number, toX: number): void {
  const at = (clientX: number, buttons: number) => ({
    clientX,
    clientY: 300,
    button: 0,
    buttons,
    pointerId: 1,
    pointerType: "mouse",
    isPrimary: true,
  });
  fireEvent.pointerDown(el, at(fromX, 1));
  fireEvent.pointerMove(el, at((fromX + toX) / 2, 1));
  fireEvent.pointerMove(el, at(toX, 1));
  fireEvent.pointerUp(el, at(toX, 0));
}

export const sum = (xs: number[]) => xs.reduce((a, b) => a + b, 0);

// Pixel widths of the panes for weights in a row of `rootWidth`, its dividers taken out.
export function widthsOf(sizes: number[], rootWidth: number): number[] {
  const row = rootWidth - DIVIDER_PX * (sizes.length - 1);
  const total = sum(sizes);
  return sizes.map((s) => (s / total) * row);
}

export const valueNow = (el: HTMLElement) => Number(el.getAttribute("aria-valuenow"));

// The first grid line a divider names, from whichever grid placement property carries it.
export function columnOf(el: HTMLElement): number | null {
  const raw = [
    el.style.gridColumnStart,
    el.style.gridColumn,
    el.style.getPropertyValue("grid-column-start"),
    el.style.getPropertyValue("grid-column"),
    /grid-column(?:-start)?\s*:\s*([^;]+)/.exec(el.getAttribute("style") ?? "")?.[1] ?? "",
  ].find((v) => v && /\d/.test(v));
  const n = raw ? /-?\d+/.exec(raw)?.[0] : undefined;
  return n === undefined ? null : Number(n);
}

const isPanesRoot = (el: Element) =>
  el.classList.contains("panes") ||
  [...el.children].some((c) => c.matches("section[data-pane-id]"));

// jsdom has no layout: the panes' root reports `width`, everything else an empty box.
export function stubPanesRow(width: number): { setWidth: (w: number) => void } {
  let current = width;
  vi.spyOn(Element.prototype, "getBoundingClientRect").mockImplementation(function (this: Element) {
    return isPanesRoot(this) ? domRect(0, current) : domRect(0, 0, 0);
  });
  for (const prop of ["clientWidth", "offsetWidth"] as const) {
    vi.spyOn(HTMLElement.prototype, prop, "get").mockImplementation(function (this: HTMLElement) {
      return isPanesRoot(this) ? current : 0;
    });
  }
  return {
    setWidth: (w: number) => {
      current = w;
    },
  };
}

export function savedLayout(): { panes: { tabs: string[]; size?: number }[] } | null {
  return JSON.parse(localStorage.getItem(LAYOUT_KEY) ?? "null");
}
