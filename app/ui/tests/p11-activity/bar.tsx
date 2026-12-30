import { act, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import type { ComponentType } from "react";
import { expect, vi } from "vitest";

export const KEY = "peroun.activityHidden";
export const MENU = "Activity bar buttons";

// The bar's order, by view id and by the name its button and its item carry.
export const VIEWS = [
  ["sessions", "Sessions"],
  ["files", "Files"],
  ["search", "Search"],
  ["extensions", "Plugins and MCP"],
  ["config", "Agent configuration"],
  ["settings", "Settings"],
] as const;
export const HIDEABLE = VIEWS.filter(([id]) => id !== "settings");

export const nav = () => screen.getByRole("navigation", { name: "Activity" });
export const activity = () => within(nav());

const startsWith = (name: string) => new RegExp(`^${name}`);

export const button = (name: string) => activity().getByRole("button", { name: startsWith(name) });
export const noButton = (name: string) =>
  expect(
    within(nav()).queryByRole("button", { name: startsWith(name), hidden: true }),
    `${name} is not drawn`,
  ).toBeNull();
// The names of the buttons the bar draws, in the bar's order.
export const drawn = () =>
  VIEWS.map(([, name]) => name).filter(
    (name) =>
      within(nav()).queryByRole("button", { name: startsWith(name), hidden: true }) !== null,
  );

// The bar alone, whichever way the module exports it.
export const renderBar = async (onSelect = vi.fn()) => {
  const mod = (await import("../../src/workspace/ActivityBar")) as unknown as Record<
    string,
    unknown
  >;
  const Bar = (mod.ActivityBar ?? mod.default) as ComponentType<Record<string, unknown>>;
  const view = render(<Bar active="sessions" onSelect={onSelect} problems={0} />);
  return { ...view, onSelect };
};

export const renderApp = async () => {
  const mod = (await import("../../src/App")) as { default: ComponentType };
  const App = mod.default;
  return render(<App />);
};

export const seed = (raw: string | null) => {
  if (raw === null) localStorage.removeItem(KEY);
  else localStorage.setItem(KEY, raw);
  window.dispatchEvent(new StorageEvent("storage", { key: KEY }));
};

export const stored = (): unknown => JSON.parse(localStorage.getItem(KEY) ?? "null");

export const openOn = async (target: HTMLElement) => {
  fireEvent.contextMenu(target, { clientX: 12, clientY: 80 });
  return screen.findByRole("menu", { name: MENU });
};

export const items = (menu: HTMLElement) => within(menu).getAllByRole("menuitemcheckbox");
export const item = (menu: HTMLElement, name: string) =>
  within(menu).getByRole("menuitemcheckbox", { name: startsWith(name) });

export const menuGone = () =>
  waitFor(() => expect(screen.queryByRole("menu")).not.toBeInTheDocument());

// Picks an item from a freshly opened checklist and waits for the menu to close.
export const flip = async (name: string, on: HTMLElement = nav()) => {
  const menu = await openOn(on);
  act(() => {
    fireEvent.click(item(menu, name));
  });
  await menuGone();
};

// A disabled item's reason: in its text, its title or its description.
export const reasonOf = (el: HTMLElement): string => {
  const ids = el.getAttribute("aria-describedby") ?? "";
  const described = ids
    .split(/\s+/)
    .map((id) => (id ? (document.getElementById(id)?.textContent ?? "") : ""))
    .join(" ");
  return [el.textContent, el.getAttribute("title"), el.getAttribute("aria-description"), described]
    .filter(Boolean)
    .join(" ");
};

// Escape where the menu takes keys: its focused item, else the menu.
export const closeMenu = (menu: HTMLElement) => {
  const active = document.activeElement;
  const target = active instanceof HTMLElement && menu.contains(active) ? active : menu;
  fireEvent.keyDown(target, { key: "Escape", code: "Escape" });
};
