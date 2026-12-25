import { render, screen } from "@testing-library/react";
import { vi } from "vitest";
import type { Notebook, NotebookCell, NotebookOutput, ViewerFile } from "../../src/api";
import NotebookView from "../../src/viewer/notebook/NotebookView";
import type { KindViewProps } from "../../src/viewer/types";
import { notebookRead } from "../../src/viewer/viewerApi";

export const FILE: ViewerFile = {
  id: "fake-notebook-id",
  path: "/fake/root/fake-notebook.ipynb",
  name: "fake-notebook.ipynb",
  kind: "notebook",
  bytes: 4096,
  modifiedMs: 1_000_000,
  mediaType: null,
  language: null,
  tooLarge: false,
  repo: null,
  relative: "fake-notebook.ipynb",
  quickLook: false,
};

export function notebook(cells: NotebookCell[], extra: Partial<Notebook> = {}): Notebook {
  return { language: "python", cells, truncated: false, ...extra };
}

export function code(outputs: NotebookOutput[], executionCount: number | null = 1): NotebookCell {
  return { kind: "code", source: "print('fake')", executionCount, outputs };
}

export function props(reloadKey = 0): KindViewProps {
  return {
    file: FILE,
    line: null,
    mode: "file",
    cwd: null,
    visible: true,
    reloadKey,
    openFile: vi.fn(),
  };
}

export async function mount(nb: Notebook) {
  vi.mocked(notebookRead).mockResolvedValue(nb);
  const result = render(<NotebookView {...props(0)} />);
  const articles = await screen.findAllByRole("article");
  return { ...result, articles };
}

export function textHost(root: ParentNode, text: string): HTMLElement | null {
  const walker = document.createTreeWalker(root as Node, NodeFilter.SHOW_TEXT);
  for (let node = walker.nextNode(); node; node = walker.nextNode()) {
    if ((node.nodeValue ?? "").includes(text)) return node.parentElement;
  }
  return null;
}

export function tinted(element: Element, stop: Element): boolean {
  for (let e: Element | null = element; e && e !== stop; e = e.parentElement) {
    if (/err|danger/i.test(e.getAttribute("class") ?? "")) return true;
  }
  return false;
}
