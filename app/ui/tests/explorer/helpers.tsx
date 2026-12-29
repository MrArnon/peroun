import { act, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { expect, vi } from "vitest";
import type { FolderEntry, FolderList, StatusEntry, StatusList } from "../../src/api";
import * as api from "../../src/api";
import { dirtyPaths, setDirty } from "../../src/editor/dirty";
import * as editorApi from "../../src/editor/editorApi";
import ExplorerPanel from "../../src/explorer/ExplorerPanel";
import type { ExplorerProps } from "../../src/explorer/ExplorerSlot";
import * as viewerApi from "../../src/viewer/viewerApi";

export const ROOT = "/fake/repo";
export const OTHER = "/fake/second-tree";

export const dir = (name: string): FolderEntry => ({
  name,
  kind: "folder",
  inside: true,
  repo: false,
});
export const file = (name: string): FolderEntry => ({
  name,
  kind: "file",
  inside: true,
  repo: false,
});
export const link = (name: string, inside: boolean): FolderEntry => ({
  name,
  kind: "link",
  inside,
  repo: false,
});

export const listing = (entries: FolderEntry[], over: Partial<FolderList> = {}): FolderList => ({
  root: ROOT,
  entries,
  total: entries.length,
  unreadable: 0,
  ...over,
});

export const st = (path: string, over: Partial<StatusEntry> = {}): StatusEntry => ({
  path,
  oldPath: null,
  staged: null,
  unstaged: null,
  untracked: false,
  ignored: false,
  conflicted: false,
  ...over,
});

export const statusOf = (entries: StatusEntry[]): StatusList => ({
  repo: true,
  branch: "fake-branch",
  entries,
  truncated: false,
});

type Answer = FolderEntry[] | FolderList | { error: string };

export function serve(levels: Record<string, Answer>) {
  vi.mocked(editorApi.filesList).mockImplementation((_cwd: string, rel: string) => {
    const answer = levels[rel];
    if (answer === undefined) return Promise.reject(`Fake: no listing for "${rel}"`);
    if ("error" in answer) return Promise.reject(answer.error);
    return Promise.resolve(Array.isArray(answer) ? listing(answer) : answer);
  });
}

export function serveStatus(entries: StatusEntry[] = []) {
  vi.mocked(editorApi.gitStatus).mockResolvedValue(statusOf(entries));
}

function resolveAll(mod: Record<string, unknown>) {
  for (const value of Object.values(mod)) {
    if (vi.isMockFunction(value)) value.mockReset().mockResolvedValue(undefined);
  }
}

export function resetMocks() {
  resolveAll(api as unknown as Record<string, unknown>);
  resolveAll(viewerApi as unknown as Record<string, unknown>);
  resolveAll(editorApi as unknown as Record<string, unknown>);
  serve({ "": [] });
  serveStatus([]);
}

export function clearDirty() {
  for (const path of dirtyPaths()) setDirty(path, false);
}

export const props = (over: Partial<ExplorerProps> = {}): ExplorerProps => ({
  folder: ROOT,
  folders: [ROOT, OTHER],
  onFolder: vi.fn(),
  openFile: vi.fn(),
  onRetarget: vi.fn(),
  epoch: 0,
  visible: true,
  ...over,
});

export function mount(over: Partial<ExplorerProps> = {}) {
  const p = props(over);
  const view = render(<ExplorerPanel {...p} />);
  const rerender = (next: Partial<ExplorerProps>) => {
    Object.assign(p, next);
    view.rerender(<ExplorerPanel {...p} />);
  };
  return { ...view, props: p, rerender };
}

export function nameOf(el: HTMLElement): string {
  let found = "";
  screen.queryAllByRole(el.getAttribute("role") ?? "treeitem", {
    name: (n, e) => {
      if (e === el) found = n;
      return false;
    },
  });
  return found;
}

const hasToken = (name: string, label: string) =>
  name === label || name.startsWith(`${label}, `) || name.split(/[\s,;()]+/).includes(label);

export function queryItem(label: string): HTMLElement | null {
  const found = screen
    .queryAllByRole("treeitem", { name: (n) => hasToken(n, label) })
    .filter((el) => el.textContent?.includes(label));
  const innermost = found.filter((el) => !found.some((o) => o !== el && el.contains(o)));
  return innermost[0] ?? null;
}

export function item(label: string): HTMLElement {
  const el = queryItem(label);
  if (!el) throw new Error(`no tree item named ${label}`);
  return el;
}

export async function findItem(label: string): Promise<HTMLElement> {
  let el: HTMLElement | null = null;
  await waitFor(() => {
    el = queryItem(label);
    expect(el).not.toBeNull();
  });
  return el as unknown as HTMLElement;
}

export const tree = () => screen.getByRole("tree");

export const labels = () =>
  screen
    .getAllByRole("treeitem")
    .map((el) => nameOf(el).split(/[\s,;()]+/)[0])
    .filter((n) => n.length > 0);

// The item's own elements, without the items nested in it.
function ownElements(el: HTMLElement): HTMLElement[] {
  const all = [el, ...el.querySelectorAll<HTMLElement>("*")];
  return all.filter((e) => e.closest('[role="treeitem"]') === el);
}

export const looks = (el: HTMLElement, pattern: RegExp) =>
  ownElements(el).some((e) => pattern.test(typeof e.className === "string" ? e.className : ""));

export const isDimmed = (el: HTMLElement) => looks(el, /dim/i);

export const isStruck = (el: HTMLElement) =>
  looks(el, /strike|struck/i) ||
  ownElements(el).some(
    (e) =>
      e.tagName === "S" || e.tagName === "DEL" || e.style.textDecoration.includes("line-through"),
  );

export const hasLetter = (el: HTMLElement, letter: string) =>
  nameOf(el)
    .split(/[\s,;()]+/)
    .includes(letter);

export const selected = () =>
  screen.queryAllByRole("treeitem").find((el) => el.getAttribute("aria-selected") === "true") ??
  null;

export function press(key: string, opts: { shiftKey?: boolean } = {}) {
  const target = selected() ?? tree();
  fireEvent.keyDown(target, { key, ...opts });
}

export async function select(label: string) {
  const el = await findItem(label);
  fireEvent.click(el);
  await waitFor(() => expect(item(label)).toHaveAttribute("aria-selected", "true"));
  return item(label);
}

export async function openFolder(label: string) {
  await select(label);
  press("ArrowRight");
  await waitFor(() => expect(item(label)).toHaveAttribute("aria-expanded", "true"));
}

export const listCalls = (rel: string) =>
  vi.mocked(editorApi.filesList).mock.calls.filter(([, r]) => r === rel).length;

export const statusCalls = () => vi.mocked(editorApi.gitStatus).mock.calls.length;

export async function settle() {
  for (let i = 0; i < 5; i += 1) {
    await act(async () => {
      await Promise.resolve();
    });
  }
}

export async function menuItem(name: string) {
  return within(await screen.findByRole("menu")).getByRole("menuitem", { name });
}

export function deferred<T>() {
  let resolve!: (value: T) => void;
  let reject!: (reason: unknown) => void;
  const promise = new Promise<T>((res, rej) => {
    resolve = res;
    reject = rej;
  });
  return { promise, resolve, reject };
}
