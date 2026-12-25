import "@testing-library/jest-dom/vitest";
import { cleanup, fireEvent, render, within } from "@testing-library/react";
import type { ComponentType } from "react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { installMatchMedia, tauri } from "../theme/harness";

vi.mock("@xterm/xterm", async () => (await import("../workspace/helpers")).xtermMock());
vi.mock("@xterm/addon-fit", async () => (await import("../workspace/helpers")).fitMock());
vi.mock("../../src/api", async () => (await import("../workspace/helpers")).createApiMock());

const KEY = "peroun.shiftTabCyclesMode";
const LABEL = "Shift+Tab in the message box changes the mode";
const DESCRIPTION = "Turn off to move focus back with Shift+Tab, as elsewhere.";

type AnyComponent = ComponentType<Record<string, unknown>>;

const load = async () => {
  const settings = (await import("../../src/workspace/SettingsView")) as unknown as Record<
    string,
    AnyComponent | undefined
  >;
  const SettingsView = settings.SettingsView ?? settings.default;
  if (!SettingsView) throw new Error("SettingsView is not exported");
  const { Composer } = (await import("../../src/chat/Composer")) as unknown as {
    Composer: AnyComponent;
  };
  const cycle = await import("../../src/chat/modeCycle");
  return { SettingsView, Composer, cycle };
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

const composerProps = (onSetMode: () => void) => ({
  sessionKey: "s-fake",
  running: false,
  mode: "plan",
  onSetMode,
  onSend: vi.fn(() => undefined),
  onInterrupt: vi.fn(),
});

const shiftTab = (el: HTMLElement) =>
  fireEvent.keyDown(el, { key: "Tab", code: "Tab", shiftKey: true });

beforeEach(() => {
  vi.resetModules();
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

test("setting_is_on_by_default", async () => {
  const { SettingsView } = await load();
  const { container } = render(<SettingsView />);
  const view = within(container);
  const box = view.getByRole("checkbox", { name: LABEL });
  expect(box).toBeChecked();
  const description = view.getByText(DESCRIPTION);
  const section = sessionsSection(container);
  expect(section).toContain(box);
  expect(section).toContain(description);
});

test("turning_it_off_restores_focus_move", async () => {
  const { SettingsView, Composer } = await load();
  const onSetMode = vi.fn();
  const { container } = render(
    <>
      <SettingsView />
      <Composer {...composerProps(onSetMode)} />
    </>,
  );
  const view = within(container);
  const message = view.getByRole("textbox", { name: "Message" });

  expect(shiftTab(message)).toBe(false);
  expect(onSetMode).toHaveBeenCalledTimes(1);

  fireEvent.click(view.getByRole("checkbox", { name: LABEL }));
  expect(view.getByRole("checkbox", { name: LABEL })).not.toBeChecked();
  expect(localStorage.getItem(KEY)).toBe("false");

  expect(shiftTab(message)).toBe(true);
  expect(onSetMode).toHaveBeenCalledTimes(1);
});

test("storage_failure_keeps_the_choice", async () => {
  const { SettingsView, Composer, cycle } = await load();
  vi.spyOn(Storage.prototype, "setItem").mockImplementation(() => {
    throw new Error("fake storage failure");
  });
  const onSetMode = vi.fn();
  const first = render(
    <>
      <SettingsView />
      <Composer {...composerProps(onSetMode)} />
    </>,
  );
  const view = within(first.container);

  fireEvent.click(view.getByRole("checkbox", { name: LABEL }));
  expect(view.getByRole("checkbox", { name: LABEL })).not.toBeChecked();
  expect(cycle.shiftTabCycles()).toBe(false);
  expect(shiftTab(view.getByRole("textbox", { name: "Message" }))).toBe(true);
  expect(onSetMode).not.toHaveBeenCalled();

  first.unmount();
  const again = render(<SettingsView />);
  expect(within(again.container).getByRole("checkbox", { name: LABEL })).not.toBeChecked();
});
