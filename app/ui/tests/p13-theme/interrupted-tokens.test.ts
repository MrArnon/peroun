// @vitest-environment node
// @ts-expect-error the UI's types leave out Node.js
import { readFileSync } from "node:fs";
// @ts-expect-error the UI's types leave out Node.js
import { fileURLToPath } from "node:url";
import { expect, test } from "vitest";

const css: string = readFileSync(
  fileURLToPath(new URL("../../src/agents/interrupted.css", import.meta.url)),
  "utf8",
).replace(/\/\*[\s\S]*?\*\//g, "");

const NAMED =
  /(?<![\w-])(white|black|red|green|blue|yellow|orange|purple|gray|grey|silver|pink|brown|navy|teal|maroon|olive|lime|aqua|fuchsia)(?![\w-])/i;

const values = (): string[] =>
  [...css.matchAll(/([\w-]+)\s*:\s*([^;{}]+)/g)]
    .filter((m) => !m[1].startsWith("--"))
    .map((m) => m[2].trim());

test("interrupted_css_holds_no_raw_colour", () => {
  expect(css.trim().length, "the file has rules").toBeGreaterThan(0);
  expect(css).toMatch(/var\(\s*--[\w-]+/);
  expect(css).not.toMatch(/#[0-9a-f]{3,8}\b/i);
  expect(css).not.toMatch(/\b(rgba?|hsla?|hwb|lab|lch|oklab|oklch|color)\(/i);
  for (const value of values()) {
    expect(value, "a named colour").not.toMatch(NAMED);
  }
});
