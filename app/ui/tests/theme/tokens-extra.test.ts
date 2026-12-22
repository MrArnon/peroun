// @vitest-environment node
// @ts-expect-error the UI's types leave out Node.js
import { readFileSync } from "node:fs";
import { expect, test } from "vitest";

const css: string = readFileSync(new URL("../../src/App.css", import.meta.url), "utf8").replace(
  /\/\*[\s\S]*?\*\//g,
  "",
);

function tokens(body: string): Record<string, string> {
  const out: Record<string, string> = {};
  for (const m of body.matchAll(/(--[\w-]+)\s*:\s*([^;]+);/g)) out[m[1]] = m[2].trim();
  return out;
}

const light = tokens(css.match(/(?:^|\})\s*:root\s*\{([^}]*)\}/)?.[1] ?? "");
const dark = {
  ...light,
  ...tokens(css.match(/:root\[data-theme="dark"\]\s*\{([^}]*)\}/)?.[1] ?? ""),
};

test("no_token_refers_to_itself_or_an_undefined_token", () => {
  for (const [theme, set] of [
    ["light", light],
    ["dark", dark],
  ] as const) {
    expect(Object.keys(set).length).toBeGreaterThan(10);
    for (const [name, value] of Object.entries(set)) {
      for (const ref of value.matchAll(/var\(\s*(--[\w-]+)/g)) {
        expect(ref[1], `${theme} ${name} refers to itself`).not.toBe(name);
        expect(set, `${theme} ${name} refers to undefined ${ref[1]}`).toHaveProperty(ref[1]);
      }
    }
  }
});

test("every_var_used_in_rules_is_defined", () => {
  for (const ref of css.matchAll(/var\(\s*(--[\w-]+)/g)) {
    expect(light, `${ref[1]} used but undefined`).toHaveProperty(ref[1]);
    expect(dark, `${ref[1]} undefined in dark`).toHaveProperty(ref[1]);
  }
});

test("border_tokens_are_hex_in_both_themes", () => {
  for (const set of [light, dark]) {
    expect(set["--border"]).toMatch(/^#[0-9a-f]{6,8}$/i);
    expect(set["--border-strong"]).toMatch(/^#[0-9a-f]{6,8}$/i);
  }
});
