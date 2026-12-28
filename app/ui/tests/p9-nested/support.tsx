import { render } from "@testing-library/react";
import { vi } from "vitest";
import type { FolderEntry, StatusList } from "../../src/api";
import * as editorApi from "../../src/editor/editorApi";
import { Icon } from "../../src/ui/icons";
import { nameOf, ROOT } from "../explorer/helpers";

export const CAPPED_TEXT = "Not checked: too many repositories";

export const repoDir = (name: string): FolderEntry => ({
  name,
  kind: "folder",
  inside: true,
  repo: true,
});
export const plainDir = (name: string): FolderEntry => ({
  name,
  kind: "folder",
  inside: true,
  repo: false,
});
export const plainFile = (name: string): FolderEntry => ({
  name,
  kind: "file",
  inside: true,
  repo: false,
});

const norm = (path: string) => path.replace(/\\/g, "/").replace(/\/+$/, "");

export const nestedPath = (rel: string) => `${ROOT}/${rel}`;

// Statuses keyed by the folder asked: ROOT for the outer one, nestedPath(rel) for a nested one.
export function serveStatuses(answers: Record<string, StatusList>) {
  vi.mocked(editorApi.gitStatus).mockImplementation((cwd: string) => {
    const answer = answers[norm(cwd)];
    if (answer === undefined) return Promise.reject(`Fake: no status for "${cwd}"`);
    return Promise.resolve(answer);
  });
}

export const statusCallsFor = (path: string) =>
  vi.mocked(editorApi.gitStatus).mock.calls.filter(([cwd]) => norm(cwd) === norm(path)).length;

export const nestedStatusCalls = () =>
  vi.mocked(editorApi.gitStatus).mock.calls.filter(([cwd]) => norm(cwd) !== norm(ROOT)).length;

// The row's own content, without the rows nested under it.
function ownCopy(el: HTMLElement): HTMLElement {
  const copy = el.cloneNode(true) as HTMLElement;
  for (const inner of copy.querySelectorAll('[role="treeitem"], [role="group"]')) inner.remove();
  return copy;
}

function description(el: HTMLElement): string {
  const ids = (el.getAttribute("aria-describedby") ?? "").split(/\s+/).filter(Boolean);
  return [
    el.getAttribute("aria-description") ?? "",
    ...ids.map((id) => document.getElementById(id)?.textContent ?? ""),
  ].join(" ");
}

export const says = (el: HTMLElement, text: string) =>
  [nameOf(el), description(el), ownCopy(el).textContent ?? ""].some((t) => t.includes(text));

let branchShape: string | null = null;

function shapeOf(svg: Element): string {
  const copy = svg.cloneNode(true) as Element;
  for (const title of copy.querySelectorAll("title")) title.remove();
  return copy.innerHTML;
}

export function hasBranchIcon(el: HTMLElement): boolean {
  if (branchShape === null) {
    const { container, unmount } = render(<Icon name="branch" />);
    const svg = container.querySelector("svg");
    branchShape = svg ? shapeOf(svg) : "";
    unmount();
  }
  const shape = branchShape;
  return [...ownCopy(el).querySelectorAll("svg")].some((svg) => shapeOf(svg) === shape);
}
