// @vitest-environment node
// @ts-expect-error the UI's types leave out Node.js
import { readFileSync } from "node:fs";
import { expect, test } from "vitest";

const read = (path: string): string =>
  readFileSync(new URL(path, import.meta.url), "utf8").replace(/\/\*[\s\S]*?\*\//g, "");
const app = read("../../src/App.css");
const config = read("../../src/config/config.css");

function tokens(re: RegExp): Record<string, string> {
  const body = app.match(re)?.[1];
  if (!body) throw new Error(`no token block for ${re}`);
  const out: Record<string, string> = {};
  for (const m of body.matchAll(/(--[\w-]+)\s*:\s*([^;]+);?/g)) out[m[1]] = m[2].trim();
  return out;
}

const light = tokens(/(?:^|\})\s*:root\s*\{([^}]*)\}/);
const dark = { ...light, ...tokens(/:root\[data-theme="dark"\]\s*\{([^}]*)\}/) };

const channel = (v: number) => {
  const s = v / 255;
  return s <= 0.03928 ? s / 12.92 : ((s + 0.055) / 1.055) ** 2.4;
};
const luminance = (hex: string) => {
  const [r, g, b] = [1, 3, 5].map((i) => parseInt(hex.slice(i, i + 2), 16));
  return 0.2126 * channel(r) + 0.7152 * channel(g) + 0.0722 * channel(b);
};
const contrast = (a: string, b: string) => {
  const [hi, lo] = [luminance(a), luminance(b)].sort((x, y) => y - x);
  return (hi + 0.05) / (lo + 0.05);
};

// The text colour a rule sets, or the page's when it sets none.
function colorOf(selector: string, t: Record<string, string>): string {
  const body = config.match(new RegExp(`(?:^|\\})\\s*\\${selector}\\s*\\{([^}]*)\\}`))?.[1];
  if (body === undefined) throw new Error(`no rule for ${selector}`);
  const token = body.match(/(?:^|;)\s*color\s*:\s*var\((--[\w-]+)\)/)?.[1] ?? "--fg";
  return t[token];
}

test("warning_and_error_lines_are_readable_on_the_panel_and_dialog_in_both_schemes", () => {
  for (const [scheme, t] of [
    ["light", light],
    ["dark", dark],
  ] as const) {
    for (const selector of [".cfg-warn", ".cfg-error"]) {
      for (const bg of ["--bg", "--surface-1-bg", "--overlay-bg"]) {
        expect(
          contrast(colorOf(selector, t), t[bg]),
          `${scheme} ${selector} on ${bg}`,
        ).toBeGreaterThanOrEqual(4.5);
      }
    }
  }
});
