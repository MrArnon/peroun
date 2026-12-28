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

function tokens(body: string): Record<string, string> {
  const out: Record<string, string> = {};
  for (const m of body.matchAll(/(--[\w-]+)\s*:\s*([^;]+);?/g)) out[m[1]] = m[2].trim();
  return out;
}

// Token rules inside a prefers-color-scheme media query.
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
      out.push({ selector: rule[1].trim(), own: tokens(rule[2]) });
    }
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

const ansiNames = (set: Record<string, string>) =>
  Object.keys(set)
    .filter((k) => k.startsWith("--ansi-"))
    .sort();

test("ansi_tokens_meet_contrast", () => {
  const light = css.match(LIGHT_BLOCK);
  const dark = css.match(DARK_BLOCK);
  if (!light || !dark) throw new Error("no light or dark token block");
  const lightSet = tokens(light[1]);
  const darkOwn = tokens(dark[1]);
  const names = ansiNames(lightSet);
  expect(names, "16 colours a theme").toHaveLength(16);
  expect(ansiNames(darkOwn), "the dark theme sets each one").toEqual(names);

  const themes: [string, Record<string, string>][] = [
    ["light", lightSet],
    ["dark", { ...lightSet, ...darkOwn }],
  ];
  for (const { selector, own } of systemBlocks()) {
    if (!("--surface" in own) && ansiNames(own).length === 0) continue;
    expect(ansiNames(own), `${selector} sets each colour`).toEqual(names);
    themes.push([`system ${selector}`, { ...lightSet, ...own }]);
  }
  for (const [theme, set] of themes) {
    const surface = resolve(set, "--surface") ?? "";
    expect(surface, `${theme} --surface`).toMatch(HEX);
    for (const name of names) {
      const colour = resolve(set, name) ?? "";
      expect(colour, `${theme} ${name}`).toMatch(HEX);
      expect(
        contrast(colour, surface),
        `${theme} ${name} ${colour} on ${surface}`,
      ).toBeGreaterThanOrEqual(4.5);
    }
  }
});
