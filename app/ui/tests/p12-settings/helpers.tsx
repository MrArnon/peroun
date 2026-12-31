import { act, fireEvent, render, screen, within } from "@testing-library/react";
import type { ComponentType } from "react";
import { expect } from "vitest";

export const KEY = "peroun.settingsFolded";

export const CATEGORIES = [
  ["appearance", "Appearance"],
  ["sessions", "Sessions"],
  ["chat", "Chat"],
  ["notifications", "Notifications"],
  ["connections", "Connections"],
  ["viewers", "Viewers"],
  ["languages", "Language servers"],
  ["agents", "Agents"],
] as const;
export const IDS = CATEGORIES.map(([id]) => id);
export const NAMES = CATEGORIES.map(([, name]) => name);
export type Name = (typeof NAMES)[number];

export const TOOL_DETAILS = "Show tool details unfolded";

export const renderSettings = async () => {
  const mod = (await import("../../src/workspace/SettingsView")) as unknown as Record<
    string,
    ComponentType | undefined
  >;
  const SettingsView = mod.SettingsView ?? mod.default;
  if (!SettingsView) throw new Error("SettingsView is not exported");
  return render(<SettingsView />);
};

export const heading = (name: string) => screen.getByRole("heading", { name, level: 3 });
export const toggle = (name: string) => within(heading(name)).getByRole("button");
export const isOpen = (name: string) => toggle(name).getAttribute("aria-expanded") === "true";

export const body = (name: string): HTMLElement => {
  const id = toggle(name).getAttribute("aria-controls");
  expect(id, `${name} names its body`).toBeTruthy();
  const el = document.getElementById(id as string);
  expect(el, `${name}'s body is in the document`).not.toBeNull();
  return el as HTMLElement;
};

export const folded = () => NAMES.filter((name) => !isOpen(name));

// Every category open but the named ones, toggles and bodies agreeing.
export const expectFolded = (names: readonly string[]) => {
  for (const name of NAMES) {
    const shut = names.includes(name);
    expect(toggle(name), name).toHaveAttribute("aria-expanded", shut ? "false" : "true");
    expect(body(name).hidden, `${name}'s body hidden`).toBe(shut);
  }
};

export const click = (el: HTMLElement) =>
  act(() => {
    fireEvent.click(el);
  });

// A native button turns Enter and Space into a click; jsdom does not, so this does it here.
export const press = (el: HTMLElement, key: "Enter" | " ") => {
  const code = key === "Enter" ? "Enter" : "Space";
  act(() => {
    fireEvent.keyDown(el, { key, code });
    if (key === "Enter") fireEvent.click(el);
    fireEvent.keyUp(el, { key, code });
    if (key === " ") fireEvent.click(el);
  });
};

export const stored = (): unknown => {
  const raw = localStorage.getItem(KEY);
  return raw === null ? null : JSON.parse(raw);
};

export const otherWindow = (value: string | null) =>
  act(() => {
    if (value === null) localStorage.removeItem(KEY);
    else localStorage.setItem(KEY, value);
    window.dispatchEvent(new StorageEvent("storage", { key: KEY, newValue: value }));
  });

export const foldAll = () => screen.getByRole("button", { name: /^(Fold all|Unfold all)$/ });
