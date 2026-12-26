// @vitest-environment node
// @ts-expect-error the UI's types leave out Node.js
import { readFileSync } from "node:fs";
import { expect, test } from "vitest";
import { columnWidths } from "../../src/viewer/table/widths";

const read = (path: string): string =>
  readFileSync(new URL(`../../src/${path}`, import.meta.url), "utf8").replace(
    /\/\*[\s\S]*?\*\//g,
    "",
  );

const rule = (css: string, selector: string): string => {
  const bodies = [...css.matchAll(/([^{};]+)\{([^{}]*)\}/g)]
    .filter(([, selectors]) => selectors.split(",").some((s) => s.trim() === selector))
    .map(([, , body]) => body);
  expect(bodies.length, selector).toBeGreaterThan(0);
  return bodies.join(";");
};

const declares = (css: string, selector: string, property: string, value: string) =>
  expect(rule(css, selector), `${selector} ${property}`).toMatch(
    new RegExp(`(^|[;\\s])${property}\\s*:\\s*${value.replace(/[.()]/g, "\\$&")}\\s*(;|$)`),
  );

// The widest common 13 px monospace advance, and the cell's padding and border.
const MONO_PX = 7.8;
const CELL_PX = 17;

test("a_column_of_dates_is_wide_enough_for_a_whole_date", () => {
  const [placed] = columnWidths(["placed"], [["2026-01-01"], ["2026-12-31"]]);
  expect(placed).toBeGreaterThanOrEqual(10 * MONO_PX + CELL_PX);
});

test("a_header_keeps_room_for_its_sort_arrow", () => {
  const [amount] = columnWidths(["amount"], [["0.50"]]);
  expect(amount).toBeGreaterThanOrEqual(("amount".length + 2) * MONO_PX + CELL_PX);
});

test("code_viewer_bars_style_their_buttons_and_fields", () => {
  const css = read("viewer/code/code.css");
  for (const selector of [".code-toolbar button", ".code-find button", ".code-goto button"]) {
    declares(css, selector, "border", "1px solid var(--border)");
    declares(css, selector, "border-radius", "var(--radius-control)");
    declares(css, selector, "background", "transparent");
  }
  for (const selector of [".code-find input", ".code-goto input"]) {
    declares(css, selector, "border", "1px solid var(--border-strong)");
    declares(css, selector, "background", "var(--surface-1-bg)");
  }
  declares(
    read("viewer/code/changes/changes.css"),
    ".code-summary button",
    "border-radius",
    "var(--radius-control)",
  );
});

test("sheet_tabs_and_the_table_find_bar_are_not_browser_buttons", () => {
  const css = read("viewer/table/table.css");
  declares(css, '.tv-tabs [role="tab"]', "background", "transparent");
  declares(css, '.tv-tabs [role="tab"]', "border-radius", "var(--radius-control)");
  declares(css, ".tv-find input", "border", "1px solid var(--border-strong)");
});

test("notebook_stderr_and_errors_carry_a_tint_not_the_button_red", () => {
  const css = read("viewer/notebook/notebook.css");
  declares(css, ".nb-stderr", "background", "var(--alert-bg)");
  declares(css, ".nb-error", "color", "var(--alert-fg)");
});
