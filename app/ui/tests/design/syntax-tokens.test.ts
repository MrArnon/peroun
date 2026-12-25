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
const HEX = /^#(?:[0-9a-f]{3}|[0-9a-f]{6})$/i;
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
const BACKGROUNDS = ["--bg", "--add-bg", "--del-bg"];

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

// Token blocks inside a prefers-color-scheme media query, each as its selector and its tokens.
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
      if (Object.keys(own).some((k) => k.startsWith("--"))) {
        out.push({ selector: rule[1].trim(), own });
      }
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

test("syntax_tokens_exist_in_both_themes", () => {
  const { light, dark } = blocks();
  for (const name of SYNTAX) {
    expect(resolve(light, name), `light ${name}`).toMatch(HEX);
    expect(dark[name], `dark ${name}`).toBeDefined();
    expect(resolve({ ...light, ...dark }, name), `dark ${name}`).toMatch(HEX);
  }
  for (const { selector, own } of systemBlocks()) {
    if (!("--bg" in own)) continue;
    for (const name of SYNTAX) expect(own[name], `${selector} ${name}`).toBeDefined();
  }
});

test("syntax_tokens_meet_contrast", () => {
  for (const [theme, set] of themes()) {
    for (const bg of BACKGROUNDS) {
      const back = resolve(set, bg) ?? "";
      expect(back, `${theme} ${bg}`).toMatch(HEX);
      for (const name of SYNTAX) {
        const fore = resolve(set, name) ?? "";
        expect(fore, `${theme} ${name}`).toMatch(HEX);
        expect(
          contrast(fore, back),
          `${theme} ${name} ${fore} on ${bg} ${back}`,
        ).toBeGreaterThanOrEqual(4.5);
      }
    }
  }
});
