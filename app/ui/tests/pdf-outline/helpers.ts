import { act, fireEvent, screen, waitFor, within } from "@testing-library/react";
import { expect, type Mock, vi } from "vitest";
import type { PdfDoc, PdfPage } from "../../src/viewer/pdf/library";
import { fakeFile } from "../media-viewer/helpers";

export type Ref = { num: number; gen: number };
export type Dest = [Ref, { name: string }, ...(number | null)[]];
export type OutlineNode = {
  title: string;
  bold: boolean;
  italic: boolean;
  color: Uint8ClampedArray;
  dest: string | Dest | null;
  url: string | null;
  unsafeUrl: string | undefined;
  newWindow: boolean | undefined;
  count: number | undefined;
  items: OutlineNode[];
};

export const PAGE = { w: 600, h: 800 };

// Page n (one-based) is the object number 100 + n.
export const ref = (page: number): Ref => ({ num: 100 + page, gen: 0 });

export function node(
  title: string,
  dest: string | Dest | null,
  items: OutlineNode[] = [],
  link: { url?: string; unsafeUrl?: string } = {},
): OutlineNode {
  return {
    title,
    bold: false,
    italic: false,
    color: new Uint8ClampedArray([0, 0, 0]),
    dest,
    url: link.url ?? null,
    unsafeUrl: link.unsafeUrl,
    newWindow: undefined,
    count: undefined,
    items,
  };
}

export type OutlineDoc = PdfDoc & {
  getOutline: Mock<() => Promise<OutlineNode[] | null>>;
  getDestination: Mock<(name: string) => Promise<Dest | null>>;
  getPageIndex: Mock<(r: Ref) => Promise<number>>;
};

export function outlineDoc(
  pages: number,
  outline: OutlineNode[] | null,
  named: Record<string, Dest> = {},
): OutlineDoc {
  const make = (n: number): PdfPage => ({
    width: PAGE.w,
    height: PAGE.h,
    render: vi.fn((_canvas: HTMLCanvasElement, _scale: number) => ({
      promise: Promise.resolve(),
      cancel: () => {},
    })),
    text: vi.fn(async () => `fake words ${n}`),
    textLayer: vi.fn(async () => {}),
  });
  return {
    pages,
    page: vi.fn(async (n: number) => make(n)),
    destroy: vi.fn<() => void>(),
    getOutline: vi.fn(async () => outline),
    getDestination: vi.fn(async (name: string) => named[name] ?? null),
    getPageIndex: vi.fn(async (r: Ref) => {
      const index = r.num - 101;
      if (index < 0 || index >= pages) throw new Error("fake bad reference");
      return index;
    }),
  };
}

export const outlineFile = fakeFile({
  id: "vf-fake-outline",
  name: "pi-fake-outline.pdf",
  path: "/fake/root/pi-fake-outline.pdf",
  kind: "pdf",
  mediaType: "application/pdf",
});

export const toolbar = () => screen.getByRole("toolbar", { name: "PDF" });
export const outlineButton = () => within(toolbar()).queryByRole("button", { name: "Outline" });

export async function openOutline(): Promise<HTMLElement> {
  const toggle = await waitFor(() => {
    const b = outlineButton();
    expect(b).not.toBeNull();
    return b as HTMLElement;
  });
  if (toggle.getAttribute("aria-expanded") !== "true") {
    await act(async () => toggle.click());
  }
  expect(toggle).toHaveAttribute("aria-expanded", "true");
  return waitFor(() => screen.getByRole("tree"));
}

// An item's own text: nested items and hidden glyphs left out.
export function ownText(el: Element): string {
  const walker = document.createTreeWalker(el, NodeFilter.SHOW_TEXT);
  let text = "";
  for (let n = walker.nextNode(); n; n = walker.nextNode()) {
    const parent = n.parentElement;
    if (!parent || parent.closest('[role="treeitem"]') !== el) continue;
    const hidden = parent.closest('[aria-hidden="true"]');
    if (hidden && el.contains(hidden)) continue;
    text += n.textContent ?? "";
  }
  return text.replace(/\s+/g, " ").trim();
}

export const allItems = () => [...document.querySelectorAll('[role="treeitem"]')];

export const item = (title: string) =>
  screen.queryAllByRole("treeitem").find((el) => ownText(el) === title);

export function current(): Element | null {
  const active = document.activeElement;
  if (active?.getAttribute("role") === "treeitem") return active;
  const id = screen.getByRole("tree").getAttribute("aria-activedescendant");
  return id ? document.getElementById(id) : null;
}

export function focusTree(): void {
  const tree = screen.getByRole("tree");
  const stop =
    tree.tabIndex >= 0
      ? tree
      : (tree.querySelector<HTMLElement>('[role="treeitem"][tabindex="0"]') ??
        (allItems()[0] as HTMLElement));
  act(() => stop.focus());
}

export async function press(key: string): Promise<void> {
  const target = document.activeElement ?? document.body;
  await act(async () => {
    target.dispatchEvent(new KeyboardEvent("keydown", { key, bubbles: true, cancelable: true }));
  });
}

const flat = (el: Element) => (el.textContent ?? "").replace(/\s+/g, " ").trim();

// "Page 3 of 20" as one text, or "Page [3] of 20" with the number in the field.
export const expectPage = (page: number, total: number) =>
  waitFor(() => {
    const whole = [...document.body.querySelectorAll("*")].filter((el) =>
      /^Page \d+ of \d+$/.test(flat(el)),
    );
    if (whole.length > 0) {
      expect(whole.map(flat)).toContain(`Page ${page} of ${total}`);
    } else {
      const field = screen.getByRole("textbox", { name: /page/i }) as HTMLInputElement;
      expect(field.value).toBe(String(page));
      expect(flat(document.body)).toMatch(new RegExp(`\\bof ${total}\\b`));
    }
  });

export const maxScrollTop = () =>
  Math.max(0, ...[...document.body.querySelectorAll("*")].map((el) => el.scrollTop));

// Clicks the element that holds the item's title.
export function clickItem(el: Element): void {
  const walker = document.createTreeWalker(el, NodeFilter.SHOW_TEXT);
  for (let n = walker.nextNode(); n; n = walker.nextNode()) {
    const parent = n.parentElement;
    if (parent && parent.closest('[role="treeitem"]') === el && (n.textContent ?? "").trim()) {
      fireEvent.click(parent);
      return;
    }
  }
  fireEvent.click(el);
}
