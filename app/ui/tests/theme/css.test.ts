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

function blocks() {
  const light = css.match(LIGHT_BLOCK);
  const dark = css.match(DARK_BLOCK);
  if (!light) throw new Error("no :root token block");
  if (!dark) throw new Error('no :root[data-theme="dark"] token block');
  return { light: tokens(light[1]), dark: tokens(dark[1]) };
}

const NAMED = [
  "black",
  "white",
  "red",
  "green",
  "blue",
  "yellow",
  "orange",
  "purple",
  "pink",
  "gray",
  "grey",
  "silver",
  "maroon",
  "olive",
  "lime",
  "aqua",
  "teal",
  "navy",
  "fuchsia",
  "brown",
  "gold",
  "cyan",
  "magenta",
  "crimson",
  "indigo",
  "violet",
  "tomato",
  "salmon",
  "coral",
  "khaki",
  "beige",
  "ivory",
  "lavender",
  "tan",
  "plum",
  "orchid",
  "turquoise",
  "darkgray",
  "darkgrey",
  "lightgray",
  "lightgrey",
  "dimgray",
  "dimgrey",
  "slategray",
  "darkred",
  "darkgreen",
  "darkblue",
  "lightblue",
  "lightgreen",
  "whitesmoke",
  "gainsboro",
  "firebrick",
  "seagreen",
];

const MODE_VARS = ["--mode-color", "--mode-tint"];

test("css_has_no_literal_colours_outside_tokens", () => {
  blocks();
  const outside = css
    .replace(new RegExp(LIGHT_BLOCK.source.replace("(?:^|\\})", ""), "g"), "")
    .replace(new RegExp(DARK_BLOCK.source, "g"), "");
  const offenders: string[] = [];
  for (const m of outside.matchAll(/([\w-]+)\s*:\s*([^;{}]+)(?:;|(?=\}))/g)) {
    const prop = m[1];
    const value = m[2].replace(/var\([^)]*\)/g, "");
    // The mode colours are set per mode on the composer; their scope has its own test.
    if (prop.startsWith("--") && !MODE_VARS.includes(prop)) {
      offenders.push(`${prop}: ${m[2]} (custom property outside token blocks)`);
      continue;
    }
    const literal =
      /#[0-9a-fA-F]{3,8}\b/.test(value) ||
      /\b(?:rgba?|hsla?|hwb|lab|lch|oklab|oklch|color)\(/i.test(value) ||
      (/color|background|border|outline|fill|stroke|shadow|caret|accent/.test(prop) &&
        NAMED.some((n) => new RegExp(`\\b${n}\\b`, "i").test(value)));
    if (literal) offenders.push(`${prop}: ${m[2]}`);
  }
  expect(offenders).toEqual([]);
});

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

function pairNames(t: Record<string, string>): string[] {
  const names = new Set<string>();
  if ("--fg" in t || "--bg" in t) names.add("");
  for (const k of Object.keys(t)) {
    const m = k.match(/^--(.+)-fg$/);
    if (m) names.add(m[1]);
  }
  return [...names];
}

test("tokens_meet_contrast_in_both_themes", () => {
  const { light, dark } = blocks();
  expect(contrast("#000000", "#ffffff")).toBeCloseTo(21, 5);
  const hex = /^#(?:[0-9a-fA-F]{3}|[0-9a-fA-F]{6})$/;

  for (const [theme, own] of [
    ["light", light],
    ["dark", { ...light, ...dark }],
  ] as const) {
    const names = pairNames(own);
    expect(names).toContain("");
    expect(names.length).toBeGreaterThan(1);
    for (const name of names) {
      const fgKey = name ? `--${name}-fg` : "--fg";
      const bgKey = name ? `--${name}-bg` : "--bg";
      const fg = own[fgKey];
      const bg = own[bgKey];
      expect(fg, `${theme} ${fgKey}`).toMatch(hex);
      expect(bg, `${theme} ${bgKey}`).toMatch(hex);
      expect(contrast(fg, bg), `${theme} ${fgKey} on ${bgKey}`).toBeGreaterThanOrEqual(4.5);
    }
  }
  expect(dark["--bg"]).toBeDefined();
  expect(dark["--fg"]).toBeDefined();
});
