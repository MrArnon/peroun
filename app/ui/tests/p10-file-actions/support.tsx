import { act, fireEvent, screen, waitFor, within } from "@testing-library/react";
import { expect, vi } from "vitest";
import type { FolderEntry } from "../../src/api";
import * as editorApi from "../../src/editor/editorApi";
import type { ExplorerProps } from "../../src/explorer/ExplorerSlot";
import { dir, file, item, mount, ROOT, serve, settle } from "../explorer/helpers";

export type Platform = "mac" | "windows" | "linux";

const NAVIGATOR: Record<Platform, { platform: string; userAgent: string }> = {
  mac: { platform: "MacIntel", userAgent: "Mozilla/5.0 (Macintosh; Fake)" },
  windows: { platform: "Win32", userAgent: "Mozilla/5.0 (Windows NT 10.0; Fake)" },
  linux: { platform: "Linux x86_64", userAgent: "Mozilla/5.0 (X11; Linux x86_64; Fake)" },
};

export function onPlatform(name: Platform) {
  vi.spyOn(navigator, "platform", "get").mockReturnValue(NAVIGATOR[name].platform);
  vi.spyOn(navigator, "userAgent", "get").mockReturnValue(NAVIGATOR[name].userAgent);
}

export const abs = (rel: string) => (rel === "" ? ROOT : `${ROOT}/${rel}`);

export type Levels = Record<string, FolderEntry[]>;

// The listing answers whatever the levels hold when it is asked, so a test can change the disk.
export function disk(levels: Levels = defaultLevels()): Levels {
  serve(levels);
  return levels;
}

export const defaultLevels = (): Levels => ({
  "": [dir("lib"), dir("src"), file(".env"), file("README.md")],
  src: [file("alpha.ts"), file("archive.tar.gz"), file("beta.ts")],
  lib: [],
});

export function mountTree(over: Partial<ExplorerProps> = {}) {
  const onRetarget = vi.fn<(from: string, to: string) => void>();
  const view = mount({ onRetarget, ...over } as Partial<ExplorerProps>);
  return { ...view, onRetarget };
}

export const done = (from: string | null, to: string) => ({ kind: "done" as const, from, to });
export const CANCELLED = { kind: "cancelled" as const };

export function answerFileOps() {
  vi.mocked(editorApi.filesCreate).mockImplementation((_cwd, rel, name) =>
    Promise.resolve(done(null, abs(rel === "" ? name : `${rel}/${name}`))),
  );
  vi.mocked(editorApi.filesRename).mockImplementation((_cwd, from, to) =>
    Promise.resolve(done(abs(from), abs(to))),
  );
  vi.mocked(editorApi.filesDelete).mockResolvedValue(CANCELLED);
}

export const fieldNamed = (name: string) => screen.findByRole("textbox", { name });
export const queryField = (name: string) => screen.queryByRole("textbox", { name });

export function typeInto(field: HTMLElement, value: string) {
  fireEvent.change(field, { target: { value } });
}

export function enter(el: HTMLElement) {
  fireEvent.keyDown(el, { key: "Enter", code: "Enter" });
}

export function pressEsc(el: HTMLElement) {
  fireEvent.keyDown(el, { key: "Escape", code: "Escape" });
}

export async function contextChoose(label: string, choice: RegExp) {
  fireEvent.contextMenu(item(label));
  const menu = await screen.findByRole("menu");
  fireEvent.click(await within(menu).findByRole("menuitem", { name: choice }));
  await settle();
}

export const NEW_FILE = /^New file…/;
export const NEW_FOLDER = /^New folder…/;
export const RENAME = /^Rename…/;
export const MOVE_TO = /^Move to…/;
export const DELETE = /^Delete/;

type Mods = { alt?: boolean; shift?: boolean; meta?: boolean; ctrl?: boolean };

export function keyOn(el: Element, key: string, code: string, mods: Mods = {}) {
  act(() => {
    fireEvent.keyDown(el, {
      key,
      code,
      altKey: mods.alt ?? false,
      shiftKey: mods.shift ?? false,
      metaKey: mods.meta ?? false,
      ctrlKey: mods.ctrl ?? false,
    });
  });
}

// The tree may keep focus on the item itself or on the tree with the item as its active descendant.
export function expectFocusOn(label: string) {
  const el = item(label);
  const active = document.activeElement as HTMLElement | null;
  if (active === el) return;
  expect(active?.getAttribute("role")).toBe("tree");
  expect(el.id).not.toBe("");
  expect(active?.getAttribute("aria-activedescendant")).toBe(el.id);
}

export async function waitFocusOn(label: string) {
  await waitFor(() => expectFocusOn(label));
}

export const bodyText = () => document.body.textContent ?? "";

export const listedUnder = (rel: string) =>
  vi.mocked(editorApi.filesList).mock.calls.filter(([, r]) => r === rel).length;
