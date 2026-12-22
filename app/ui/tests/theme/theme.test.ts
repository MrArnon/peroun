import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { installMatchMedia, resetEnvironment, tauri } from "./harness";

declare const process: {
  on(event: string, listener: (reason: unknown) => void): void;
  off(event: string, listener: (reason: unknown) => void): void;
};

async function load() {
  return import("../../src/theme");
}

beforeEach(resetEnvironment);
afterEach(() => vi.restoreAllMocks());

test("defaults_to_system_and_follows_os", async () => {
  installMatchMedia(false);
  let theme = await load();
  expect(theme.getThemeChoice()).toBe("system");
  expect(theme.resolvedTheme()).toBe("light");

  resetEnvironment();
  installMatchMedia(true);
  theme = await load();
  expect(theme.getThemeChoice()).toBe("system");
  expect(theme.resolvedTheme()).toBe("dark");
});

test("os_change_updates_resolved_theme_live", async () => {
  const os = installMatchMedia(false);
  const theme = await load();
  const seen: string[] = [];
  const off = theme.onResolvedThemeChange((t) => seen.push(t));

  os.fire(true);
  expect(theme.resolvedTheme()).toBe("dark");
  os.fire(false);
  expect(theme.resolvedTheme()).toBe("light");
  expect(seen).toEqual(["dark", "light"]);

  off();
  os.fire(true);
  expect(seen).toEqual(["dark", "light"]);
});

test("choice_persists_and_applies_data_theme", async () => {
  installMatchMedia(false);
  let theme = await load();
  theme.setThemeChoice("dark");
  expect(localStorage.getItem("peroun.theme")).toBe("dark");
  expect(theme.getThemeChoice()).toBe("dark");
  expect(theme.resolvedTheme()).toBe("dark");

  resetEnvironment();
  localStorage.setItem("peroun.theme", "dark");
  installMatchMedia(false);
  theme = await load();
  expect(theme.getThemeChoice()).toBe("dark");
  theme.initTheme();
  expect(document.documentElement.dataset.theme).toBe("dark");
  expect(document.documentElement.style.colorScheme).toBe("dark");

  theme.setThemeChoice("light");
  expect(theme.resolvedTheme()).toBe("light");
  expect(document.documentElement.dataset.theme).toBe("light");
  expect(document.documentElement.style.colorScheme).toBe("light");
});

test("system_choice_calls_set_theme_null", async () => {
  installMatchMedia(true);
  const theme = await load();
  theme.initTheme();
  expect(tauri.setTheme).toHaveBeenLastCalledWith(null);
  expect(document.documentElement.dataset.theme).toBe("dark");

  theme.setThemeChoice("light");
  expect(tauri.setTheme).toHaveBeenLastCalledWith("light");

  theme.setThemeChoice("system");
  expect(tauri.setTheme).toHaveBeenLastCalledWith(null);
  expect(document.documentElement.dataset.theme).toBe("dark");
});

test("storage_failure_falls_back_to_system", async () => {
  installMatchMedia(true);
  const theme = await load();
  vi.spyOn(Storage.prototype, "getItem").mockImplementation(() => {
    throw new Error("denied");
  });
  vi.spyOn(Storage.prototype, "setItem").mockImplementation(() => {
    throw new Error("denied");
  });
  expect(theme.getThemeChoice()).toBe("system");
  expect(() => theme.setThemeChoice("light")).not.toThrow();
  expect(() => theme.initTheme()).not.toThrow();

  vi.restoreAllMocks();
  localStorage.setItem("peroun.theme", "purple");
  expect(theme.getThemeChoice()).toBe("system");
  localStorage.removeItem("peroun.theme");
  expect(theme.getThemeChoice()).toBe("system");
});

test("set_theme_failure_is_ignored", async () => {
  installMatchMedia(false);
  const theme = await load();
  const unhandled = vi.fn();
  process.on("unhandledRejection", unhandled);

  tauri.setTheme.mockRejectedValue(new Error("no window"));
  expect(() => theme.initTheme()).not.toThrow();
  expect(() => theme.setThemeChoice("dark")).not.toThrow();

  tauri.setTheme.mockImplementation(() => {
    throw new Error("sync failure");
  });
  expect(() => theme.setThemeChoice("light")).not.toThrow();

  await new Promise((r) => setTimeout(r, 10));
  process.off("unhandledRejection", unhandled);
  expect(unhandled).not.toHaveBeenCalled();
  expect(theme.getThemeChoice()).toBe("light");
  expect(document.documentElement.dataset.theme).toBe("light");
});

test("terminal_theme_differs_by_theme", async () => {
  installMatchMedia(false);
  const { terminalTheme } = await load();
  const light = terminalTheme("light");
  const dark = terminalTheme("dark");
  expect(light).not.toEqual(dark);
  expect(light.background).not.toBe(dark.background);
  expect(light.foreground).not.toBe(dark.foreground);
  for (const t of [light, dark]) {
    for (const key of ["background", "foreground", "cursor", "selectionBackground"] as const) {
      expect(typeof t[key]).toBe("string");
      expect(t[key].length).toBeGreaterThan(0);
    }
  }
});
