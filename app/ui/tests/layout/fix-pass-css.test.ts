// @vitest-environment node
// @ts-expect-error the UI's types leave out Node.js
import { readFileSync } from "node:fs";
import { expect, test } from "vitest";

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

test("available_row_marketplace_shrinks_before_the_name", () => {
  const css = read("extensions/plugins/plugins.css");
  declares(css, ".plg-avail-from", "flex-shrink", "1000");
});

test("installed_row_cuts_the_name_and_keeps_its_controls_on_the_line", () => {
  const css = read("extensions/plugins/plugins.css");
  declares(css, ".plg-row > .plg-line", "flex-wrap", "nowrap");
  declares(css, ".plg-row > .plg-line > *", "flex-shrink", "0");
  declares(css, ".plg-row > .plg-line > .plg-name", "flex-shrink", "1");
  declares(css, ".plg-row > .plg-line > .plg-name", "text-overflow", "ellipsis");
  declares(css, ".plg-row > .plg-line > .plg-name", "white-space", "nowrap");
});

test("installed_row_cuts_a_long_version_too", () => {
  const css = read("extensions/plugins/plugins.css");
  declares(css, ".plg-row > .plg-line > .plg-muted", "flex-shrink", "1");
  declares(css, ".plg-row > .plg-line > .plg-muted", "text-overflow", "ellipsis");
});

test("menu_items_use_the_panel_text_size_wherever_the_layer_is_portalled", () => {
  const css = read("extensions/extensions.css");
  declares(css, ".ext-menu-layer", "font-size", "var(--text-ui)");
});

test("a_button_in_a_server_row_keeps_the_panel_button_size", () => {
  const css = read("extensions/mcp/mcp.css");
  declares(css, ".mcp-row-line .dialog-button", "font-size", "var(--text-ui)");
});

test("plugin_buttons_have_the_same_padding_as_the_other_panel_buttons", () => {
  const plugins = read("extensions/plugins/plugins.css");
  declares(plugins, ".plg-button", "padding", "var(--space-1) var(--space-3)");
});

test("server_row_cuts_the_address_and_keeps_its_controls_on_the_first_line", () => {
  const css = read("extensions/mcp/mcp.css");
  declares(css, ".mcp-row-head", "flex-wrap", "nowrap");
  declares(css, ".mcp-row-head > *", "flex-shrink", "0");
  for (const part of [".mcp-row-head > .mcp-name", ".mcp-row-head > .mcp-target"]) {
    declares(css, part, "flex-shrink", "1");
    declares(css, part, "text-overflow", "ellipsis");
    declares(css, part, "white-space", "nowrap");
  }
});
