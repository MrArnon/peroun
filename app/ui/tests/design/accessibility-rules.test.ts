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

function block(at: RegExp): string {
  const start = css.search(at);
  if (start < 0) throw new Error(`no block for ${at}`);
  const open = css.indexOf("{", start);
  let depth = 0;
  for (let i = open; i < css.length; i++) {
    if (css[i] === "{") depth++;
    else if (css[i] === "}" && --depth === 0) return css.slice(open + 1, i);
  }
  throw new Error("unbalanced braces");
}

test("placeholder_meets_aa_on_every_field_background", () => {
  for (const [theme, t] of [
    ["light", light],
    ["dark", dark],
  ] as const) {
    for (const bg of ["--surface-1-bg", "--surface-2-bg", "--placeholder-bg"]) {
      expect(
        contrast(t["--placeholder-fg"], t[bg]),
        `${theme} --placeholder-fg on ${bg}`,
      ).toBeGreaterThanOrEqual(4.5);
    }
  }
  expect(contrast(light["--placeholder-fg"], "#ffffff")).toBeGreaterThanOrEqual(4.5);
});

test("muted_text_meets_aa_on_both_surfaces", () => {
  for (const t of [light, dark]) {
    for (const bg of ["--surface-1-bg", "--surface-2-bg"]) {
      expect(contrast(t["--muted-fg"], t[bg]), bg).toBeGreaterThanOrEqual(4.5);
    }
  }
});

test("reduced_motion_overrides_class_transitions_and_pseudo_elements", () => {
  const body = block(/@media[^{]*prefers-reduced-motion\s*:\s*reduce[^{]*\{/);
  const selector = body.slice(0, body.indexOf("{"));
  expect(selector).toMatch(/(^|,)\s*\*\s*(,|$)/);
  expect(selector).toMatch(/\*::before/);
  expect(selector).toMatch(/\*::after/);
  expect(body).toMatch(/transition\s*:\s*none\s*!important/);
  expect(body).toMatch(/animation\s*:\s*none\s*!important/);
});

test("forced_colors_keep_the_sidebar_resize_focus_visible", () => {
  const body = block(/@media[^{]*forced-colors\s*:\s*active[^{]*\{/);
  const rule = body.match(/\.sidebar-resize:focus-visible\s*\{([^}]*)\}/);
  expect(rule?.[1]).toMatch(/outline\s*:\s*2px\s+solid\s+(Highlight|CanvasText)/);
});

test("starting_dot_is_a_ring_not_a_fill", () => {
  const rule = css.match(/(?:^|\n)\.status-starting\s*\{([^}]*)\}/)?.[1] ?? "";
  expect(rule).toMatch(/border\s*:\s*\d+px\s+solid/);
  expect(rule).toMatch(/background\s*:\s*transparent/);
});
