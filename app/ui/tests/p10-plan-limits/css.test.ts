// @vitest-environment node
// @ts-expect-error the UI's types leave out Node.js
import { readFileSync } from "node:fs";
import { expect, test } from "vitest";

const read = (f: string): string =>
  readFileSync(new URL(`../../src/${f}`, import.meta.url), "utf8").replace(/\/\*[\s\S]*?\*\//g, "");

function tokens(body: string): Record<string, string> {
  const out: Record<string, string> = {};
  for (const m of body.matchAll(/(--[\w-]+)\s*:\s*([^;]+);/g)) out[m[1]] = m[2].trim();
  return out;
}

test("both_themes_have_tokens", () => {
  const app = read("App.css");
  const own = read("chat/planLimits/planLimits.css");
  const light = tokens(app.match(/(?:^|\})\s*:root\s*\{([^}]*)\}/)?.[1] ?? "");
  const dark = {
    ...light,
    ...tokens(app.match(/:root\[data-theme="dark"\]\s*\{([^}]*)\}/)?.[1] ?? ""),
  };
  const used = [...own.matchAll(/var\(\s*(--[\w-]+)/g)].map((m) => m[1]);
  expect(used.length).toBeGreaterThan(0);
  for (const name of used) {
    expect(light, `${name} undefined in light`).toHaveProperty(name);
    expect(dark, `${name} undefined in dark`).toHaveProperty(name);
  }
  expect(own).not.toMatch(/#[0-9a-f]{3,8}\b/i);
  expect(own).not.toMatch(/\b(?:rgba?|hsla?|hwb|lab|lch|oklch|oklab|color)\(/i);
  expect(own).not.toMatch(/:\s*(?:white|black|red|orange|yellow|green|blue|gray|grey)\s*[;}]/i);
});
