import { cleanup, fireEvent, render, within } from "@testing-library/react";
import type { ComponentType } from "react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { installMatchMedia, tauri } from "../theme/harness";
import { LINKS_KEY } from "./helpers";

vi.mock("@xterm/xterm", async () => (await import("../workspace/helpers")).xtermMock());
vi.mock("@xterm/addon-fit", async () => (await import("../workspace/helpers")).fitMock());
vi.mock("../../src/api", async () => (await import("../workspace/helpers")).createApiMock());

const LABEL = "Open file links in Peroun";

const loadSettings = async () => {
  const mod = (await import("../../src/workspace/SettingsView")) as unknown as Record<
    string,
    ComponentType | undefined
  >;
  const SettingsView = mod.SettingsView ?? mod.default;
  if (!SettingsView) throw new Error("SettingsView is not exported");
  return SettingsView;
};

const headingLevel = (el: Element): number | null => {
  const tag = /^H([1-6])$/.exec(el.tagName);
  if (tag) return Number(tag[1]);
  if (el.getAttribute("role") === "heading") return Number(el.getAttribute("aria-level") ?? 2);
  return null;
};

const sessionsSection = (root: HTMLElement) => {
  const heading = within(root).getByRole("heading", { name: "Sessions" });
  const level = headingLevel(heading) ?? 6;
  const elements: Element[] = [];
  const walker = document.createTreeWalker(root, NodeFilter.SHOW_ELEMENT);
  let inside = false;
  for (let node = walker.nextNode(); node; node = walker.nextNode()) {
    if (node === heading) inside = true;
    if (!inside || !(node instanceof Element)) continue;
    const other = headingLevel(node);
    if (node !== heading && other !== null && other <= level) break;
    elements.push(node);
  }
  return elements;
};

const toggle = (root: HTMLElement) => {
  const view = within(root);
  const found =
    view.queryByRole("switch", { name: LABEL }) ?? view.queryByRole("checkbox", { name: LABEL });
  if (!found) throw new Error(`no switch named ${LABEL}`);
  return found;
};

const isOn = (el: HTMLElement) =>
  el instanceof HTMLInputElement ? el.checked : el.getAttribute("aria-checked") === "true";

beforeEach(() => {
  localStorage.clear();
  tauri.setTheme.mockReset();
  tauri.setTheme.mockResolvedValue(undefined);
  installMatchMedia(false);
});

afterEach(() => {
  cleanup();
  vi.restoreAllMocks();
  localStorage.clear();
});

test("settings_switch_round_trips", async () => {
  const SettingsView = await loadSettings();
  const { linksOpenInViewer } = await import("../../src/viewer/openFile");
  const first = render(<SettingsView />);
  const box = toggle(first.container);
  expect(isOn(box)).toBe(true);
  expect(sessionsSection(first.container)).toContain(box);
  expect(linksOpenInViewer()).toBe(true);

  fireEvent.click(box);
  expect(isOn(toggle(first.container))).toBe(false);
  expect(localStorage.getItem(LINKS_KEY)).toBe("system");
  expect(linksOpenInViewer()).toBe(false);

  first.unmount();
  const again = render(<SettingsView />);
  expect(isOn(toggle(again.container))).toBe(false);
});
