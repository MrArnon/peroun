// @ts-expect-error the UI's types leave out Node.js
import { readFileSync } from "node:fs";
// @ts-expect-error the UI's types leave out Node.js
import { fileURLToPath } from "node:url";
import type { AnsiSpan, NotebookOutput, WidgetNode } from "../../src/api";

export function span(text: string, extra: Partial<AnsiSpan> = {}): AnsiSpan {
  return { text, fg: null, bg: null, bold: false, italic: false, underline: false, ...extra };
}

export function node(model: string, extra: Partial<WidgetNode> = {}): WidgetNode {
  return {
    model,
    label: null,
    value: null,
    min: null,
    max: null,
    options: [],
    selected: [],
    orientation: null,
    titles: [],
    image: null,
    html: null,
    outputs: [],
    children: [],
    shown: true,
    ...extra,
  };
}

export function widget(n: WidgetNode): NotebookOutput {
  return { kind: "widget", widget: n, reason: null };
}

function source(relative: string): string {
  const url = import.meta.url.replace(/tests\/notebook-widgets\/[^/]+$/, `src/${relative}`);
  return readFileSync(fileURLToPath(url), "utf8");
}

export function ansiTokens(): string[] {
  const names: string[] = [];
  for (const m of source("App.css").matchAll(/(--ansi-[\w-]+)\s*:/g)) {
    if (!names.includes(m[1])) names.push(m[1]);
  }
  return names;
}

export function injectNotebookCss(): HTMLStyleElement {
  const style = document.createElement("style");
  style.textContent = source("viewer/notebook/notebook.css");
  document.head.appendChild(style);
  return style;
}

export function varName(value: string): string | null {
  return /^\s*var\(\s*(--[\w-]+)/.exec(value)?.[1] ?? null;
}

export function textHosts(root: ParentNode, text: string): HTMLElement[] {
  const out: HTMLElement[] = [];
  const walker = document.createTreeWalker(root as Node, NodeFilter.SHOW_TEXT);
  for (let n = walker.nextNode(); n; n = walker.nextNode()) {
    if ((n.nodeValue ?? "").includes(text) && n.parentElement) out.push(n.parentElement);
  }
  return out;
}

export function before(a: Node, b: Node): boolean {
  return (a.compareDocumentPosition(b) & Node.DOCUMENT_POSITION_FOLLOWING) !== 0;
}

export function commonAncestor(a: Element, b: Element): Element | null {
  for (let e: Element | null = a; e; e = e.parentElement) if (e.contains(b)) return e;
  return null;
}

const MARKS = ["aria-selected", "aria-checked", "aria-pressed", "aria-current"];

export function marked(element: Element, stop: Element): boolean {
  for (let e: Element | null = element; e && e !== stop; e = e.parentElement) {
    if (MARKS.some((name) => e?.getAttribute(name) === "true")) return true;
    if (e instanceof HTMLOptionElement && e.selected) return true;
    if (e instanceof HTMLInputElement && e.checked) return true;
    if (e instanceof HTMLLabelElement) {
      const control = e.control ?? e.querySelector("input");
      if (control instanceof HTMLInputElement && control.checked) return true;
    }
  }
  return false;
}

const CONTROLS = "input, button, select, textarea";

export function controls(root: Element): HTMLElement[] {
  return [...root.querySelectorAll<HTMLElement>(CONTROLS)];
}

export function stillControl(el: HTMLElement): boolean {
  const off = (el as HTMLInputElement).disabled === true || el.getAttribute("tabindex") === "-1";
  return off && el.getAttribute("aria-disabled") === "true";
}

export function inputValues(root: Element): string[] {
  return [...root.querySelectorAll<HTMLInputElement | HTMLTextAreaElement>("input, textarea")].map(
    (el) => el.value,
  );
}
