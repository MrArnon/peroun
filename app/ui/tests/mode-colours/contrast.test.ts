// @vitest-environment node
// @ts-expect-error the UI's types leave out Node.js
import { readFileSync } from "node:fs";
import { expect, test } from "vitest";

const css: string = readFileSync(new URL("../../src/App.css", import.meta.url), "utf8").replace(
  /\/\*[\s\S]*?\*\//g,
  "",
);

function tokens(re: RegExp): Record<string, string> {
  const body = css.match(re)?.[1];
  if (!body) throw new Error(`no token block for ${re}`);
  const out: Record<string, string> = {};
  for (const m of body.matchAll(/(--[\w-]+)\s*:\s*([^;]+);?/g)) out[m[1]] = m[2].trim();
  return out;
}

const light = tokens(/(?:^|\})\s*:root\s*\{([^}]*)\}/);
const dark = { ...light, ...tokens(/:root\[data-theme="dark"\]\s*\{([^}]*)\}/) };

type Rgb = [number, number, number];

function hex(set: Record<string, string>, name: string, seen: string[] = []): string {
  const value = set[name];
  if (value === undefined) throw new Error(`${name} is not defined`);
  const ref = value.match(/^var\(\s*(--[\w-]+)\s*\)$/);
  if (ref) {
    if (seen.includes(ref[1])) throw new Error(`${name} refers to itself`);
    return hex(set, ref[1], [...seen, name]);
  }
  if (!/^#([0-9a-f]{3}|[0-9a-f]{6})$/i.test(value)) throw new Error(`${name} is not hex: ${value}`);
  return value;
}

function rgb(h: string): Rgb {
  let s = h.slice(1);
  if (s.length === 3) s = [...s].map((c) => c + c).join("");
  return [0, 2, 4].map((i) => parseInt(s.slice(i, i + 2), 16)) as Rgb;
}

function channel(v: number): number {
  const s = v / 255;
  return s <= 0.03928 ? s / 12.92 : ((s + 0.055) / 1.055) ** 2.4;
}

function luminance(c: Rgb): number {
  return 0.2126 * channel(c[0]) + 0.7152 * channel(c[1]) + 0.0722 * channel(c[2]);
}

function contrast(a: Rgb, b: Rgb): number {
  const [hi, lo] = [luminance(a), luminance(b)].sort((x, y) => y - x);
  return (hi + 0.05) / (lo + 0.05);
}

// color-mix(in srgb, c p%, transparent) composited over an opaque surface.
function tintOver(c: Rgb, percent: number, surface: Rgb): Rgb {
  const p = percent / 100;
  return [0, 1, 2].map((i) => c[i] * p + surface[i] * (1 - p)) as Rgb;
}

const THEMES = [
  ["light", light, { plan: 18, acceptEdits: 7, auto: 0, bypassPermissions: 16 }],
  ["dark", dark, { plan: 18, acceptEdits: 10, auto: 0, bypassPermissions: 16 }],
] as const;

const COLOURS = {
  plan: "--mode-plan",
  acceptEdits: "--fg",
  auto: "--mode-auto",
  bypassPermissions: "--mode-bypass",
} as const;

test("helpers_are_sound", () => {
  expect(contrast(rgb("#000000"), rgb("#ffffff"))).toBeCloseTo(21, 5);
  expect(tintOver(rgb("#ffffff"), 50, rgb("#000000"))).toEqual([127.5, 127.5, 127.5]);
  expect(tintOver(rgb("#123456"), 0, rgb("#abcdef"))).toEqual(rgb("#abcdef"));
});

test("colours_pass_against_surfaces", () => {
  for (const [theme, set] of THEMES) {
    for (const [mode, token] of Object.entries(COLOURS)) {
      const colour = rgb(hex(set, token));
      for (const surface of ["--surface-2-bg", "--surface-1-bg"]) {
        expect(
          contrast(colour, rgb(hex(set, surface))),
          `${theme} ${mode} (${token}) against ${surface}`,
        ).toBeGreaterThanOrEqual(3);
      }
    }
  }
});

test("labels_pass_on_tints", () => {
  for (const [theme, set, tints] of THEMES) {
    for (const [mode, token] of Object.entries(COLOURS)) {
      const colour = rgb(hex(set, token));
      const percent = tints[mode as keyof typeof tints];
      for (const [label, surface] of [
        ["--surface-1-fg", "--surface-1-bg"],
        ["--fg", "--surface-2-bg"],
      ] as const) {
        const tinted = tintOver(colour, percent, rgb(hex(set, surface)));
        expect(
          contrast(rgb(hex(set, label)), tinted),
          `${theme} ${label} on the ${mode} tint over ${surface}`,
        ).toBeGreaterThanOrEqual(4.5);
      }
    }
  }
});
