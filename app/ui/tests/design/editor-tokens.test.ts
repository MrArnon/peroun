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
const SYNTAX = [
  "keyword",
  "string",
  "comment",
  "number",
  "function",
  "type",
  "constant",
  "tag",
  "punctuation",
].map((name) => `--syntax-${name}`);
const BEHIND_TEXT = ["--editor-selection", "--editor-active-line"];
const ON_BG = [
  "--editor-cursor",
  "--editor-not-saved",
  "--diag-error",
  "--diag-warning",
  "--diag-info",
];
const EDITOR = [...BEHIND_TEXT, ...ON_BG];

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

function systemBlocks(): { selector: string; own: Record<string, string> }[] {
  const out: { selector: string; own: Record<string, string> }[] = [];
  for (const media of css.matchAll(/@media[^{]*prefers-color-scheme[^{]*\{/g)) {
    let depth = 1;
    let end = (media.index ?? 0) + media[0].length;
    for (; end < css.length && depth > 0; end++) {
      if (css[end] === "{") depth++;
      else if (css[end] === "}") depth--;
    }
    const inner = css.slice((media.index ?? 0) + media[0].length, end - 1);
    for (const rule of inner.matchAll(/([^{}]+)\{([^{}]*)\}/g)) {
      const own = tokens(rule[2]);
      if ("--bg" in own) out.push({ selector: rule[1].trim(), own });
    }
  }
  return out;
}

function themes(): [string, Record<string, string>][] {
  const { light, dark } = blocks();
  const out: [string, Record<string, string>][] = [
    ["light", light],
    ["dark", { ...light, ...dark }],
  ];
  for (const { selector, own } of systemBlocks()) {
    out.push([`system ${selector}`, { ...light, ...own }]);
  }
  return out;
}

function resolve(set: Record<string, string>, name: string): string | undefined {
  let value = set[name];
  for (let hops = 0; value && hops < 8; hops++) {
    const ref = value.match(/^var\(\s*(--[\w-]+)\s*(?:,[^)]*)?\)$/);
    if (!ref) break;
    value = set[ref[1]];
  }
  return value;
}

type Rgba = [number, number, number, number];

// Hex (3, 4, 6 or 8 digits) or rgb()/rgba(); a colour with alpha is laid over `under`.
function parse(value: string | undefined, under?: Rgba): Rgba | null {
  if (!value) return null;
  const v = value.trim().toLowerCase();
  let out: Rgba | null = null;
  const hex = v.match(/^#([0-9a-f]{3,8})$/);
  if (hex && [3, 4, 6, 8].includes(hex[1].length)) {
    let h = hex[1];
    if (h.length <= 4) h = [...h].map((c) => c + c).join("");
    const n = [0, 2, 4, 6].map((i) => (i < h.length ? parseInt(h.slice(i, i + 2), 16) : 255));
    out = [n[0], n[1], n[2], n[3] / 255];
  }
  const fn = v.match(/^rgba?\(([^)]*)\)$/);
  if (fn) {
    const parts = fn[1].split(/[\s,/]+/).filter(Boolean);
    const num = (p: string, scale: number) =>
      p.endsWith("%") ? (parseFloat(p) / 100) * scale : parseFloat(p);
    const [r, g, b] = parts.slice(0, 3).map((p) => num(p, 255));
    const a = parts[3] === undefined ? 1 : num(parts[3], 1);
    if ([r, g, b, a].every(Number.isFinite)) out = [r, g, b, a];
  }
  const top = out;
  if (!top) return null;
  if (top[3] >= 1) return top;
  if (!under) return null;
  const mix = (i: number) => top[i] * top[3] + under[i] * (1 - top[3]);
  return [mix(0), mix(1), mix(2), 1];
}

function channel(v: number): number {
  const s = v / 255;
  return s <= 0.03928 ? s / 12.92 : ((s + 0.055) / 1.055) ** 2.4;
}

function luminance([r, g, b]: Rgba): number {
  return 0.2126 * channel(r) + 0.7152 * channel(g) + 0.0722 * channel(b);
}

function contrast(a: Rgba, b: Rgba): number {
  const [hi, lo] = [luminance(a), luminance(b)].sort((x, y) => y - x);
  return (hi + 0.05) / (lo + 0.05);
}

test("editor_tokens_exist_in_both_themes", () => {
  const { light, dark } = blocks();
  for (const name of EDITOR) {
    expect(light[name], `light ${name}`).toBeDefined();
    expect(dark[name], `dark ${name}`).toBeDefined();
  }
  const system = systemBlocks();
  expect(system.length, "a system-theme token block").toBeGreaterThan(0);
  for (const { selector, own } of system) {
    for (const name of EDITOR) expect(own[name], `${selector} ${name}`).toBeDefined();
  }
});

test("editor_tokens_meet_contrast", () => {
  for (const [theme, set] of themes()) {
    const bg = parse(resolve(set, "--bg"));
    expect(bg, `${theme} --bg ${resolve(set, "--bg")}`).not.toBeNull();
    if (!bg) continue;
    for (const behind of BEHIND_TEXT) {
      const back = parse(resolve(set, behind), bg);
      expect(back, `${theme} ${behind} ${resolve(set, behind)}`).not.toBeNull();
      if (!back) continue;
      for (const name of SYNTAX) {
        const fore = parse(resolve(set, name), back);
        expect(fore, `${theme} ${name}`).not.toBeNull();
        if (!fore) continue;
        expect(contrast(fore, back), `${theme} ${name} on ${behind}`).toBeGreaterThanOrEqual(4.5);
      }
    }
    for (const name of ON_BG) {
      const fore = parse(resolve(set, name), bg);
      expect(fore, `${theme} ${name} ${resolve(set, name)}`).not.toBeNull();
      if (!fore) continue;
      expect(contrast(fore, bg), `${theme} ${name} on --bg`).toBeGreaterThanOrEqual(3);
    }
  }
});
