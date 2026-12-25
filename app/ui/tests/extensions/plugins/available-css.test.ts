// @vitest-environment node
// @ts-expect-error the UI's types leave out Node.js
import { readFileSync } from "node:fs";
import { expect, test } from "vitest";

const css: string = readFileSync(
  new URL("../../../src/extensions/plugins/plugins.css", import.meta.url),
  "utf8",
).replace(/\/\*[\s\S]*?\*\//g, "");

const rule = (selector: string): string => {
  const bodies = [...css.matchAll(/([^{};]+)\{([^{}]*)\}/g)]
    .filter(([, selectors]) => selectors.split(",").some((s) => s.trim() === selector))
    .map(([, , body]) => body);
  expect(bodies.length, selector).toBeGreaterThan(0);
  return bodies.join(";");
};

const declares = (selector: string, property: string, value: string) => {
  const escaped = (text: string) => text.replace(/[.*+?^${}()|[\]\\-]/g, "\\$&");
  expect(rule(selector), `${selector} ${property}`).toMatch(
    new RegExp(
      `(^|[;\\s])${escaped(property)}\\s*:\\s*${escaped(value)}\\s*(!important\\s*)?(;|$)`,
    ),
  );
};

test("row_styles_keep_install_on_the_line", () => {
  declares(".plg-avail-line", "display", "flex");
  declares(".plg-avail-line", "flex-wrap", "nowrap");
  for (const selector of [".plg-avail-name", ".plg-avail-from"]) {
    declares(selector, "min-width", "0");
    declares(selector, "overflow", "hidden");
    declares(selector, "text-overflow", "ellipsis");
    declares(selector, "white-space", "nowrap");
  }
  declares(".plg-clamp", "-webkit-line-clamp", "2");
  declares(".plg-clamp", "display", "-webkit-box");
  declares(".plg-clamp", "-webkit-box-orient", "vertical");
  declares(".plg-clamp", "overflow", "hidden");
});
