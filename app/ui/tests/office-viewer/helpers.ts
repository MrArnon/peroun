import { within } from "@testing-library/react";
import { expect, vi } from "vitest";
import type { Slide, SlideDeck, ViewerFile } from "../../src/api";
import type { KindViewProps } from "../../src/viewer/types";

const file = (id: string, name: string, kind: ViewerFile["kind"]): ViewerFile => ({
  id,
  path: `/fake/office/${name}`,
  name,
  kind,
  bytes: 4096,
  modifiedMs: 1_000,
  mediaType: null,
  language: null,
  tooLarge: false,
  repo: null,
  relative: null,
  quickLook: false,
});

export const docxFile = file("fake-docx-1", "fake-sample.docx", "docx");
export const pptxFile = file("fake-pptx-1", "fake-deck.pptx", "pptx");

export const viewProps = (f: ViewerFile, reloadKey = 0): KindViewProps => ({
  file: f,
  line: null,
  mode: "file",
  cwd: null,
  visible: true,
  reloadKey,
  openFile: vi.fn(),
});

export const slide = (number: number, over: Partial<Slide> = {}): Slide => ({
  number,
  hidden: false,
  title: `Fake title ${number}`,
  blocks: [],
  notes: null,
  ...over,
});

export const deck = (slides: Slide[], over: Partial<SlideDeck> = {}): SlideDeck => ({
  slides,
  thumbnail: null,
  truncated: false,
  ...over,
});

export const PAGE_HTML =
  '<section class="docx-wrapper"><section class="docx" style="width: 800px; min-height: 1000px">' +
  '<article><p>Fake page text</p><a href="https://x.test">x</a></article></section></section>';

// The library renders asynchronously; the pause lets the cleared body be seen before the pages.
export async function fakeRender(_bytes: ArrayBuffer, body: HTMLElement, _styles: HTMLElement) {
  await new Promise((resolve) => setTimeout(resolve, 0));
  body.innerHTML = PAGE_HTML;
}

export function shadowHost(container: HTMLElement): HTMLElement | undefined {
  return [...container.querySelectorAll<HTMLElement>("*")].find((el) => el.shadowRoot);
}

export function composedParent(el: Element): Element | null {
  if (el.parentElement) return el.parentElement;
  const parent = el.parentNode;
  return parent instanceof ShadowRoot ? parent.host : null;
}

export function allElements(container: HTMLElement): HTMLElement[] {
  const out: HTMLElement[] = [];
  const walk = (root: ParentNode) => {
    for (const el of root.querySelectorAll<HTMLElement>("*")) {
      out.push(el);
      if (el.shadowRoot) walk(el.shadowRoot);
    }
  };
  walk(container);
  return out;
}

export function notesToggle(article: HTMLElement): HTMLElement {
  return (
    within(article).queryByRole("button", { name: "Notes" }) ?? within(article).getByText("Notes")
  );
}

export function notesShown(article: HTMLElement, text: string): boolean {
  const notes = within(article).queryByText(text);
  if (!notes) return false;
  try {
    expect(notes).toBeVisible();
    return true;
  } catch {
    return false;
  }
}
