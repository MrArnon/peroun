// @vitest-environment node
// @ts-expect-error the UI's types leave out Node.js
import { readFileSync } from "node:fs";
// @ts-expect-error the UI's types leave out Node.js
import { fileURLToPath } from "node:url";
import { expect, test } from "vitest";

const css: string = readFileSync(
  fileURLToPath(new URL("../../../src/extensions/extensions.css", import.meta.url)),
  "utf8",
).replace(/\/\*[\s\S]*?\*\//g, "");

const body = (selector: string): string => {
  for (const m of css.matchAll(/([^{}]+)\{([^{}]*)\}/g)) {
    if (m[1].trim() === selector) return m[2];
  }
  throw new Error(`no rule for ${selector}`);
};

test("menu_items_fit_inside_the_layer", () => {
  expect(body(".ext-menu-item")).toMatch(/box-sizing:\s*border-box/);
});

test("menu_wrapper_does_not_position_the_layer", () => {
  expect(body(".ext-menu")).not.toMatch(/position:/);
});
