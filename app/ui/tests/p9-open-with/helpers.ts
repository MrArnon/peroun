import { screen, within } from "@testing-library/react";
import { vi } from "vitest";

export type Platform = "mac" | "windows" | "linux";

const NAVIGATOR: Record<Platform, { platform: string; userAgent: string }> = {
  mac: { platform: "MacIntel", userAgent: "Mozilla/5.0 (Macintosh; Fake)" },
  windows: { platform: "Win32", userAgent: "Mozilla/5.0 (Windows NT 10.0; Fake)" },
  linux: { platform: "Linux x86_64", userAgent: "Mozilla/5.0 (X11; Linux x86_64; Fake)" },
};

export const onPlatform = (name: Platform) => {
  vi.spyOn(navigator, "platform", "get").mockReturnValue(NAVIGATOR[name].platform);
  vi.spyOn(navigator, "userAgent", "get").mockReturnValue(NAVIGATOR[name].userAgent);
};

export const OPEN_WITH = "Open with…";

export const OPENED = { outcome: "opened" } as const;
export const CANCELLED = { outcome: "cancelled" } as const;

// Accessible names of a menu's items, in order.
export const choiceNames = (menu: HTMLElement): string[] => {
  const items = within(menu).getAllByRole("menuitem");
  const names = new Map<HTMLElement, string>();
  within(menu).queryAllByRole("menuitem", {
    name: (n, el) => {
      names.set(el as HTMLElement, n);
      return false;
    },
  });
  return items.map((el) => names.get(el) ?? "");
};

export const openMenu = (name?: string) =>
  name === undefined
    ? screen.findByRole("menu", {}, { timeout: 3000 })
    : screen.findByRole("menu", { name }, { timeout: 3000 });

export const callOrder = (fn: unknown, i = 0) =>
  vi.mocked(fn as () => void).mock.invocationCallOrder[i];
