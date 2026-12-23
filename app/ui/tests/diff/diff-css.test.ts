// @vitest-environment node
// @ts-expect-error the UI's types leave out Node.js
import { readFileSync } from "node:fs";
import { expect, test } from "vitest";

const css: string = readFileSync(new URL("../../src/App.css", import.meta.url), "utf8").replace(
  /\/\*[\s\S]*?\*\//g,
  "",
);

const LIGHT_BLOCK = /(?:^|\})\s*:root\s*\{([^}]*)\}/;
const DARK_BLOCK = /:root\[data-theme="dark"\]\s*\{([^}]*)\}/;

function tokens(body: string): Record<string, string> {
  const out: Record<string, string> = {};
  for (const m of body.matchAll(/(--[\w-]+)\s*:\s*([^;]+);?/g)) out[m[1]] = m[2].trim();
  return out;
}

function channel(v: number): number {
  const s = v / 255;
  return s <= 0.03928 ? s / 12.92 : ((s + 0.055) / 1.055) ** 2.4;
}

function luminance(hex: string): number {
  let h = hex.slice(1);
  if (h.length === 3) h = [...h].map((c) => c + c).join("");
  const [r, g, b] = [0, 2, 4].map((i) => parseInt(h.slice(i, i + 2), 16));
  return 0.2126 * channel(r) + 0.7152 * channel(g) + 0.0722 * channel(b);
}

function contrast(a: string, b: string): number {
  const [hi, lo] = [luminance(a), luminance(b)].sort((x, y) => y - x);
  return (hi + 0.05) / (lo + 0.05);
}

test("diff_pairs_meet_aa", () => {
  const light = css.match(LIGHT_BLOCK);
  const dark = css.match(DARK_BLOCK);
  if (!light) throw new Error("no :root token block");
  if (!dark) throw new Error('no :root[data-theme="dark"] token block');
  const lightTokens = tokens(light[1]);
  const darkTokens = { ...lightTokens, ...tokens(dark[1]) };
  const hex = /^#(?:[0-9a-fA-F]{3}|[0-9a-fA-F]{6})$/;

  for (const [theme, own] of [
    ["light", lightTokens],
    ["dark", darkTokens],
  ] as const) {
    for (const name of ["add", "del", "add-word", "del-word"]) {
      const fg = own[`--${name}-fg`];
      const bg = own[`--${name}-bg`];
      expect(fg, `${theme} --${name}-fg`).toMatch(hex);
      expect(bg, `${theme} --${name}-bg`).toMatch(hex);
      expect(contrast(fg, bg), `${theme} --${name}-fg on --${name}-bg`).toBeGreaterThanOrEqual(4.5);
    }
  }
  for (const name of ["add", "del", "add-word", "del-word"]) {
    expect(tokens(dark[1])[`--${name}-bg`], `dark overrides --${name}-bg`).toBeDefined();
  }
});
