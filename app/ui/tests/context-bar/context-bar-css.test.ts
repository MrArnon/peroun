// @vitest-environment node
// @ts-expect-error the UI's types leave out Node.js
import { readFileSync } from "node:fs";
import { expect, test } from "vitest";

const strip = (text: string) => text.replace(/\/\*[\s\S]*?\*\//g, "");

const appCss: string = strip(readFileSync(new URL("../../src/App.css", import.meta.url), "utf8"));
const barCss: string = strip(
  readFileSync(new URL("../../src/chat/context-bar.css", import.meta.url), "utf8"),
);

const LIGHT_BLOCK = /(?:^|\})\s*:root\s*\{([^}]*)\}/;
const DARK_BLOCK = /:root\[data-theme="dark"\]\s*\{([^}]*)\}/;
const HEX = /^#(?:[0-9a-fA-F]{3}|[0-9a-fA-F]{6})$/;

function tokens(body: string): Record<string, string> {
  const out: Record<string, string> = {};
  for (const m of body.matchAll(/(--[\w-]+)\s*:\s*([^;]+);?/g)) out[m[1]] = m[2].trim();
  return out;
}

function themes(): Record<"light" | "dark", Record<string, string>> {
  const light = appCss.match(LIGHT_BLOCK);
  const dark = appCss.match(DARK_BLOCK);
  if (!light) throw new Error("no :root token block");
  if (!dark) throw new Error('no :root[data-theme="dark"] token block');
  const l = tokens(light[1]);
  return { light: l, dark: { ...l, ...tokens(dark[1]) } };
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

// Each @media block whose prelude matches, with its balanced body.
function mediaBlocks(css: string, prelude: RegExp): { start: number; end: number; body: string }[] {
  const out: { start: number; end: number; body: string }[] = [];
  for (const m of css.matchAll(/@media([^{]*)\{/g)) {
    if (!prelude.test(m[1])) continue;
    const open = (m.index ?? 0) + m[0].length;
    let depth = 1;
    let i = open;
    while (i < css.length && depth > 0) {
      if (css[i] === "{") depth += 1;
      else if (css[i] === "}") depth -= 1;
      i += 1;
    }
    out.push({ start: m.index ?? 0, end: i, body: css.slice(open, i - 1) });
  }
  return out;
}

function withoutBlocks(css: string, blocks: { start: number; end: number }[]): string {
  let out = "";
  let at = 0;
  for (const b of blocks) {
    out += css.slice(at, b.start);
    at = b.end;
  }
  return out + css.slice(at);
}

// Declarations of every rule whose selector list contains `selector` exactly.
function rules(css: string, selector: string): string {
  const bodies: string[] = [];
  for (const m of css.matchAll(/([^{}]+)\{([^{}]*)\}/g)) {
    const selectors = m[1].split(",").map((s) => s.trim().replace(/\s+/g, " "));
    if (selectors.includes(selector)) bodies.push(m[2]);
  }
  return bodies.join(";");
}

const NO_PREFERENCE = /prefers-reduced-motion\s*:\s*no-preference/;

test("fill_contrast_in_both_themes", () => {
  expect(barCss).not.toMatch(/#[0-9a-fA-F]{3,8}\b/);
  expect(barCss).not.toMatch(/\b(?:rgba?|hsla?|hwb|lab|lch|oklab|oklch|color)\(/i);
  expect(barCss, "no new tokens").not.toMatch(/(?:^|[;{\s])--[\w-]+\s*:/);

  const motion = mediaBlocks(barCss, NO_PREFERENCE);
  const still = withoutBlocks(barCss, motion);

  const track = rules(still, ".context-track");
  expect(track).toMatch(/(?:^|[;\s])height\s*:\s*3px/);
  expect(track).toMatch(/background(?:-color)?\s*:\s*var\(--border\)/);

  expect(rules(still, ".context-fill")).toMatch(/background(?:-color)?\s*:\s*var\(--accent-bg\)/);
  expect(rules(still, ".context-bar[data-near] .context-fill")).toMatch(
    /background(?:-color)?\s*:\s*var\(--warn-bg\)/,
  );

  const note = rules(still, ".context-label");
  expect(note).toMatch(/(?:^|[;\s])color\s*:\s*var\(--muted-fg\)/);
  expect(note).toMatch(/font-size\s*:\s*var\(--text-caption\)/);

  expect(still, "transitions only without reduced motion").not.toMatch(/transition/);
  expect(motion.length).toBeGreaterThan(0);
  expect(motion.map((b) => b.body).join("")).toMatch(/transition[\w-]*\s*:[^;}]*width/);

  const t = themes();
  for (const theme of ["light", "dark"] as const) {
    const own = t[theme];
    expect(own["--bg"], `${theme} --bg`).toMatch(HEX);
    for (const name of ["--accent-bg", "--warn-bg"]) {
      expect(own[name], `${theme} ${name}`).toMatch(HEX);
      expect(contrast(own[name], own["--bg"]), `${theme} ${name} on --bg`).toBeGreaterThanOrEqual(
        3,
      );
    }
  }
});
