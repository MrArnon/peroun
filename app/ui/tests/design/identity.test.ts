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

function themes(): Record<"light" | "dark", Record<string, string>> {
  const light = css.match(LIGHT_BLOCK);
  const dark = css.match(DARK_BLOCK);
  if (!light) throw new Error("no :root token block");
  if (!dark) throw new Error('no :root[data-theme="dark"] token block');
  const l = tokens(light[1]);
  return { light: l, dark: { ...l, ...tokens(dark[1]) } };
}

function channel(v: number): number {
  const s = v / 255;
  return s <= 0.03928 ? s / 12.92 : ((s + 0.055) / 1.055) ** 2.4;
}

function rgb(hex: string): [number, number, number] {
  let h = hex.slice(1);
  if (h.length === 3) h = [...h].map((c) => c + c).join("");
  return [0, 2, 4].map((i) => parseInt(h.slice(i, i + 2), 16)) as [number, number, number];
}

function contrast(a: string, b: string): number {
  const lum = (hex: string) => {
    const [r, g, bl] = rgb(hex);
    return 0.2126 * channel(r) + 0.7152 * channel(g) + 0.0722 * channel(bl);
  };
  const [hi, lo] = [lum(a), lum(b)].sort((x, y) => y - x);
  return (hi + 0.05) / (lo + 0.05);
}

function hue(hex: string): number {
  const [r, g, b] = rgb(hex).map((v) => v / 255);
  const max = Math.max(r, g, b);
  const min = Math.min(r, g, b);
  const d = max - min;
  if (d === 0) return 0;
  let h: number;
  if (max === r) h = ((g - b) / d) % 6;
  else if (max === g) h = (b - r) / d + 2;
  else h = (r - g) / d + 4;
  return (h * 60 + 360) % 360;
}

const HEX = /^#(?:[0-9a-fA-F]{3}|[0-9a-fA-F]{6})$/;

test("roles_meet_aa_in_both_themes", () => {
  const t = themes();
  const roles: Record<string, (h: number) => boolean> = {
    accent: (h) => h >= 220 && h <= 260,
    warn: (h) => h >= 35 && h <= 55,
    ok: (h) => h >= 100 && h <= 150,
    danger: (h) => h <= 15 || h >= 345,
  };
  for (const theme of ["light", "dark"] as const) {
    const own = t[theme];
    for (const [role, inRange] of Object.entries(roles)) {
      const bg = own[`--${role}-bg`];
      const fg = own[`--${role}-fg`];
      expect(bg, `${theme} --${role}-bg`).toMatch(HEX);
      expect(fg, `${theme} --${role}-fg`).toMatch(HEX);
      expect(contrast(fg, bg), `${theme} --${role}-fg on --${role}-bg`).toBeGreaterThanOrEqual(4.5);
      const h = hue(bg);
      expect(inRange(h), `${theme} --${role}-bg hue ${h.toFixed(1)}`).toBe(true);
    }
    expect(contrast(own["--fg"], own["--bg"]), `${theme} --fg on --bg`).toBeGreaterThanOrEqual(4.5);
  }
});
