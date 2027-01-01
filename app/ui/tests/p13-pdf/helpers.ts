import { vi } from "vitest";
import type { PdfDoc, PdfPage } from "../../src/viewer/pdf/library";

export const SPAN = 16_000_000;
export const GAP = 12;

export function fakeDoc(pages: number, heightOf: (n: number) => number = () => 800) {
  const page = vi.fn(
    async (n: number): Promise<PdfPage> => ({
      width: 600,
      height: heightOf(n),
      render: () => ({ promise: Promise.resolve(), cancel: () => {} }),
      text: async () => "fake",
      textLayer: async () => {},
    }),
  );
  const doc: PdfDoc = { pages, page, destroy: () => {} };
  return doc;
}

// The height each element was given, as assigned: jsdom drops a negative length.
const assigned = new WeakMap<CSSStyleDeclaration, string>();

function ownerOf(key: string): object | null {
  let proto: object | null = Object.getPrototypeOf(document.createElement("div").style);
  while (proto && !Object.getOwnPropertyDescriptor(proto, key))
    proto = Object.getPrototypeOf(proto);
  return proto;
}

export function recordHeights(): () => void {
  const heightOwner = ownerOf("height");
  const setOwner = ownerOf("setProperty");
  const height = heightOwner && Object.getOwnPropertyDescriptor(heightOwner, "height");
  const setProperty = setOwner && Object.getOwnPropertyDescriptor(setOwner, "setProperty");
  if (heightOwner && height?.set) {
    const set = height.set;
    Object.defineProperty(heightOwner, "height", {
      ...height,
      set(this: CSSStyleDeclaration, v: unknown) {
        assigned.set(this, String(v ?? ""));
        set.call(this, v);
      },
    });
  }
  if (setOwner && typeof setProperty?.value === "function") {
    const original = setProperty.value as CSSStyleDeclaration["setProperty"];
    Object.defineProperty(setOwner, "setProperty", {
      ...setProperty,
      value(this: CSSStyleDeclaration, name: string, value: string | null, priority?: string) {
        if (name === "height") assigned.set(this, String(value ?? ""));
        return original.call(this, name, value, priority);
      },
    });
  }
  return () => {
    if (heightOwner && height) Object.defineProperty(heightOwner, "height", height);
    if (setOwner && setProperty) Object.defineProperty(setOwner, "setProperty", setProperty);
  };
}

export const assignedHeight = (el: HTMLElement): string =>
  assigned.get(el.style) ?? el.style.height;

export const heightOf = (el: HTMLElement): number => {
  const value = assignedHeight(el);
  return value ? Number.parseFloat(value) : 0;
};

export const laidOutBoxes = () => [...document.querySelectorAll<HTMLElement>(".pdf-pages > *")];
export const pageBoxes = () => [
  ...document.querySelectorAll<HTMLElement>(".pdf-pages > .pdf-page"),
];
export const spacers = () => laidOutBoxes().filter((el) => !el.classList.contains("pdf-page"));
export const mountedPages = () =>
  [...document.querySelectorAll<HTMLElement>(".pdf-page")].map((b) => Number(b.dataset.page));

export const heights = () => laidOutBoxes().reduce((sum, el) => sum + heightOf(el), 0);
export const laidOut = () => laidOutBoxes().reduce((sum, el) => sum + heightOf(el) + GAP, 0);
