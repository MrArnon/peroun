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

const HEX = /^#(?:[0-9a-fA-F]{3}|[0-9a-fA-F]{6})$/;

test("spacing_and_type_tokens_defined", () => {
  const { light, dark } = blocks();
  const sized: Record<string, string> = {
    "--space-1": "4px",
    "--space-2": "8px",
    "--space-3": "12px",
    "--space-4": "16px",
    "--space-5": "24px",
    "--space-6": "32px",
    "--radius-control": "4px",
    "--radius-card": "8px",
    "--radius-pill": "999px",
    "--text-caption": "11px",
    "--text-small": "12px",
    "--text-ui": "13px",
    "--text-body": "14px",
    "--text-title": "16px",
    "--text-display": "20px",
  };
  for (const [name, value] of Object.entries(sized)) {
    expect(light[name], `light ${name}`).toBe(value);
    expect(dark[name] ?? light[name], `dark ${name}`).toBe(value);
  }
  for (const name of ["--font-ui", "--font-mono"]) {
    expect(light[name], name).toBeTruthy();
    expect(light[name], name).toMatch(/,/);
  }
  expect(light["--font-mono"]).toMatch(/monospace/i);
  expect(light["--focus"]).toMatch(HEX);
  expect((dark["--focus"] ?? light["--focus"]) as string).toMatch(HEX);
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

test("all_pairs_meet_aa_in_both_themes", () => {
  const { light, dark } = blocks();
  const required = [
    "surface-1",
    "surface-2",
    "overlay",
    "accent",
    "ok",
    "warn",
    "danger",
    "info",
    "add",
    "del",
  ];
  for (const [theme, own] of [
    ["light", light],
    ["dark", { ...light, ...dark }],
  ] as const) {
    const names = new Set<string>(required);
    for (const k of Object.keys(own)) {
      const m = k.match(/^--(.+)-fg$/);
      if (m) names.add(m[1]);
    }
    for (const name of names) {
      const fg = own[`--${name}-fg`];
      const bg = own[`--${name}-bg`];
      expect(fg, `${theme} --${name}-fg`).toMatch(HEX);
      expect(bg, `${theme} --${name}-bg`).toMatch(HEX);
      expect(contrast(fg, bg), `${theme} --${name}-fg on --${name}-bg`).toBeGreaterThanOrEqual(4.5);
    }
  }
});

function blockEnd(text: string, open: number): number {
  let depth = 0;
  for (let i = open; i < text.length; i++) {
    if (text[i] === "{") depth++;
    else if (text[i] === "}" && --depth === 0) return i;
  }
  throw new Error("unbalanced braces");
}

test("no_literal_font_sizes_outside_tokens", () => {
  blocks();
  const outside = css
    .replace(new RegExp(LIGHT_BLOCK.source.replace("(?:^|\\})", ""), "g"), "")
    .replace(new RegExp(DARK_BLOCK.source, "g"), "");
  const offenders: string[] = [];
  for (const m of outside.matchAll(/(?<![\w-])font-size\s*:\s*([^;{}]+)/g)) {
    if (
      !/^var\(--text-[\w-]+\)$/.test(m[1].trim()) &&
      !/^(inherit|initial|unset)$/.test(m[1].trim())
    ) {
      offenders.push(m[1].trim());
    }
  }
  expect(offenders).toEqual([]);
});

test("reduced_motion_disables_transitions", () => {
  const at = css.search(/@media[^{]*prefers-reduced-motion\s*:\s*reduce[^{]*\{/);
  expect(at).toBeGreaterThanOrEqual(0);
  const open = css.indexOf("{", at);
  const body = css.slice(open + 1, blockEnd(css, open));
  const decl = body.match(/(?<![\w-])transition(?:-property|-duration)?\s*:\s*([^;}]+)/g) ?? [];
  expect(decl.length).toBeGreaterThan(0);
  expect(body).toMatch(/(?<![\w-])transition\s*:\s*none\b/);
  expect(body).toMatch(/\*/);
});
