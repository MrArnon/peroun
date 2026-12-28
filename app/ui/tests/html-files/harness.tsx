import { render, screen, waitFor } from "@testing-library/react";
import { Suspense } from "react";
import { expect } from "vitest";
import type { ViewerFile } from "../../src/api";
import { FRAME_CSP, withCsp } from "../../src/viewer/frame/srcdoc";
import HtmlView from "../../src/viewer/html/HtmlView";
import type { KindViewProps } from "../../src/viewer/types";
import { viewProps } from "../markdown-html-viewer/helpers";
import { htmlFile } from "./tree";

export const META = `<meta http-equiv="Content-Security-Policy" content="${FRAME_CSP}">`;

export function view(file: ViewerFile = htmlFile(), over: Partial<KindViewProps> = {}) {
  return (
    <Suspense fallback={null}>
      <HtmlView {...viewProps(file, over)} />
    </Suspense>
  );
}

export function renderPage(file: ViewerFile = htmlFile(), over: Partial<KindViewProps> = {}) {
  return render(view(file, over));
}

export function srcdocOf(container: HTMLElement): string {
  return container.querySelector("iframe")?.getAttribute("srcdoc") ?? "";
}

export const parse = (html: string) => new DOMParser().parseFromString(html, "text/html");

/** Waits for the page with its files: the first frame text that is not the plain page. */
export async function inlined(container: HTMLElement, page: string) {
  let srcdoc = "";
  await waitFor(() => {
    srcdoc = srcdocOf(container);
    expect(srcdoc).not.toBe("");
    expect(srcdoc).not.toBe(withCsp(page));
  });
  return { srcdoc, doc: parse(srcdoc) };
}

export async function plain(container: HTMLElement, page: string) {
  await waitFor(() => expect(srcdocOf(container)).toBe(withCsp(page)));
}

export function styleText(doc: Document): string {
  return [...doc.querySelectorAll("style")].map((s) => s.textContent ?? "").join("\n");
}

/** The deepest element whose text matches, so a wrapper holding several lines is not taken. */
export function statusLine(pattern: RegExp): HTMLElement | null {
  const all = [...document.body.querySelectorAll<HTMLElement>("*")].filter((el) =>
    pattern.test(el.textContent ?? ""),
  );
  return all.find((el) => !all.some((other) => other !== el && el.contains(other))) ?? null;
}

export async function findStatus(pattern: RegExp): Promise<HTMLElement> {
  let found: HTMLElement | null = null;
  await waitFor(() => {
    found = statusLine(pattern);
    expect(found).not.toBeNull();
  });
  return found as unknown as HTMLElement;
}

export function tooltipOf(el: HTMLElement): string {
  for (let at: HTMLElement | null = el; at; at = at.parentElement) {
    const title = at.getAttribute("title");
    if (title) return title;
  }
  return "";
}

export function control(name: string): HTMLElement {
  for (const role of ["button", "switch", "checkbox", "radio", "tab"] as const) {
    const found = screen.queryByRole(role, { name });
    if (found) return found;
  }
  throw new Error(`no control named ${name}`);
}
