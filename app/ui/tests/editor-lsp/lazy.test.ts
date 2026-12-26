// @vitest-environment node
// @ts-expect-error the UI's types leave out Node.js
import { readFileSync } from "node:fs";
import { expect, test } from "vitest";

const read = (path: string): string =>
  readFileSync(new URL(`../../src/${path}`, import.meta.url), "utf8");

test("language_settings_is_lazy", () => {
  const slot = read("editor/lsp/LanguageSettingsSlot.tsx");
  expect(slot).toMatch(/import\(\s*["']\.\/LanguageSettings(?:\.tsx)?["']\s*\)/);
  expect(slot).not.toMatch(
    /^\s*(?:import|export)\s[^;]*?from\s+["']\.\/LanguageSettings(?:\.tsx)?["']/m,
  );
  expect(slot).not.toMatch(/^\s*import\s+["']\.\/LanguageSettings(?:\.tsx)?["']/m);
});
