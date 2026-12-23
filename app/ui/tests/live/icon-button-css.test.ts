// @vitest-environment node
// @ts-expect-error the UI's types leave out Node.js
import { readFileSync } from "node:fs";
import { expect, test } from "vitest";

const css: string = readFileSync(new URL("../../src/App.css", import.meta.url), "utf8").replace(
  /\/\*[\s\S]*?\*\//g,
  "",
);
const rules = [...css.matchAll(/([^{}]+)\{([^}]*)\}/g)].map(([, sel, body]) => ({
  sel: sel.split(",").map((s) => s.trim()),
  body,
}));

test("tab_button_svg_keeps_flex_none_and_no_background", () => {
  const own = rules.filter((r) => r.sel.includes(".tab-button svg"));
  expect(own.length).toBeGreaterThan(0);
  const body = own.map((r) => r.body).join(";");
  expect(body).toMatch(/flex\s*:\s*none/);
  expect(body).not.toMatch(/background|color\s*:/);
});

test("icon_button_hover_rule_lists_only_the_hover_selector", () => {
  const hover = rules.filter((r) => r.sel.includes(".icon-button:hover"));
  expect(hover).toHaveLength(1);
  expect(hover[0].sel).toEqual([".icon-button:hover"]);
});
