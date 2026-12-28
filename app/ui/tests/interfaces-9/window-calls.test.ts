// @ts-expect-error the UI's types leave out Node.js
import { readdirSync, readFileSync, statSync } from "node:fs";
// @ts-expect-error the UI's types leave out Node.js
import { fileURLToPath } from "node:url";
import { afterEach, expect, test, vi } from "vitest";

const tauri = vi.hoisted(() => ({ invoke: vi.fn() }));

vi.mock("@tauri-apps/api/core", () => ({ invoke: tauri.invoke }));

import { windowIsFocused, windowSetBadge, windowSetTheme } from "../../src/ui/windowCalls";

afterEach(() => vi.clearAllMocks());

const MAIN = "main";

test("window_calls_invoke_the_window_commands", async () => {
  tauri.invoke.mockReset().mockResolvedValue(true);
  await expect(windowIsFocused()).resolves.toBe(true);
  expect(tauri.invoke.mock.calls).toEqual([["plugin:window|is_focused", { label: MAIN }]]);

  tauri.invoke.mockReset().mockResolvedValue(false);
  await expect(windowIsFocused()).resolves.toBe(false);

  tauri.invoke.mockReset().mockRejectedValue(new Error("fake: no window"));
  await expect(windowIsFocused()).resolves.toBe(false);
  tauri.invoke.mockReset().mockImplementation(() => {
    throw new Error("fake: no bridge");
  });
  await expect(windowIsFocused()).resolves.toBe(false);

  tauri.invoke.mockReset().mockResolvedValue(undefined);
  await windowSetBadge(3);
  await windowSetBadge(undefined);
  expect(tauri.invoke.mock.calls).toEqual([
    ["plugin:window|set_badge_count", { label: MAIN, value: 3 }],
    ["plugin:window|set_badge_count", { label: MAIN, value: undefined }],
  ]);

  tauri.invoke.mockReset().mockResolvedValue(undefined);
  await windowSetTheme("dark");
  await windowSetTheme("light");
  await windowSetTheme(null);
  expect(tauri.invoke.mock.calls).toEqual([
    ["plugin:window|set_theme", { label: MAIN, value: "dark" }],
    ["plugin:window|set_theme", { label: MAIN, value: "light" }],
    ["plugin:window|set_theme", { label: MAIN, value: null }],
  ]);
});

const src: string = fileURLToPath(new URL("../../src/", import.meta.url));

const files = (dir: string): string[] =>
  (readdirSync(dir) as string[]).flatMap((name) => {
    const path = `${dir}${name}`;
    if (statSync(path).isDirectory()) return files(`${path}/`);
    return /\.(ts|tsx|js|jsx|mts)$/.test(name) ? [path] : [];
  });

test("window_calls_leave_the_first_chunk", () => {
  const all = files(src);
  expect(all.length).toBeGreaterThan(50);
  const importers = all
    .filter((path) => !path.slice(src.length).startsWith("demo/"))
    .filter((path) => /["']@tauri-apps\/api\/window["']/.test(readFileSync(path, "utf8")))
    .map((path) => path.slice(src.length));
  expect(importers, "only the demo imports the window module").toEqual([]);

  for (const user of ["theme.ts", "notify.ts"]) {
    const text: string = readFileSync(`${src}${user}`, "utf8");
    expect(text, `${user} calls the window through ui/windowCalls`).toMatch(
      /from\s*["']\.\/ui\/windowCalls(?:\.ts)?["']/,
    );
  }
});
