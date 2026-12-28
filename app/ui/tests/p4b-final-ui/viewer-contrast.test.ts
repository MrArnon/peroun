// @vitest-environment node
// @ts-expect-error the UI's types leave out Node.js
import { readFileSync } from "node:fs";
import { expect, test } from "vitest";

const read = (path: string): string =>
  readFileSync(new URL(`../../src/${path}`, import.meta.url), "utf8").replace(
    /\/\*[\s\S]*?\*\//g,
    "",
  );

const app = read("App.css");
type Tokens = Record<string, string>;

function tokens(body: string): Tokens {
  const out: Tokens = {};
  for (const m of body.matchAll(/(--[\w-]+)\s*:\s*([^;]+);?/g)) out[m[1]] = m[2].trim();
  return out;
}

function themes(): [string, Tokens][] {
  const light = app.match(/(?:^|\})\s*:root\s*\{([^}]*)\}/);
  const dark = app.match(/:root\[data-theme="dark"\]\s*\{([^}]*)\}/);
  if (!light || !dark) throw new Error("token blocks not found");
  const base = tokens(light[1]);
  return [
    ["light", base],
    ["dark", { ...base, ...tokens(dark[1]) }],
  ];
}

function resolve(set: Tokens, value: string): string {
  let v = value;
  for (let hops = 0; hops < 8; hops++) {
    const ref = v.match(/^var\(\s*(--[\w-]+)\s*\)$/);
    if (!ref) break;
    v = set[ref[1]] ?? "";
  }
  expect(v, value).toMatch(/^#[0-9a-f]{6}$/i);
  return v;
}

// The last declaration of `prop` in a rule whose selector list names `selector`.
function declared(css: string, selector: string, prop: string): string {
  let found: string | undefined;
  for (const rule of css.matchAll(/([^{}]+)\{([^{}]*)\}/g)) {
    const selectors = rule[1].split(",").map((s) => s.trim());
    if (!selectors.includes(selector)) continue;
    const m = rule[2].match(new RegExp(`(?:^|;)\\s*${prop}\\s*:\\s*([^;]+)`));
    if (m) found = m[1].trim();
  }
  if (!found) throw new Error(`${selector} sets no ${prop}`);
  return found;
}

function luminance(hex: string): number {
  const [r, g, b] = [1, 3, 5].map((i) => {
    const s = parseInt(hex.slice(i, i + 2), 16) / 255;
    return s <= 0.03928 ? s / 12.92 : ((s + 0.055) / 1.055) ** 2.4;
  });
  return 0.2126 * r + 0.7152 * g + 0.0722 * b;
}

function contrast(a: string, b: string): number {
  const [hi, lo] = [luminance(a), luminance(b)].sort((x, y) => y - x);
  return (hi + 0.05) / (lo + 0.05);
}

function expectReadable(set: Tokens, theme: string, fore: string, back: string) {
  const f = resolve(set, fore);
  const b = resolve(set, back);
  expect(contrast(f, b), `${theme}: ${fore} ${f} on ${back} ${b}`).toBeGreaterThanOrEqual(4.5);
}

test("the_lines_changed_note_is_readable_on_its_card", () => {
  const review = read("viewer/review/review.css");
  const back = declared(review, ".review-card", "background");
  const fore = declared(review, ".review-card-note", "color");
  for (const [theme, set] of themes()) expectReadable(set, theme, fore, back);
});

test("a_selected_line_range_keeps_its_code_readable", () => {
  const code = read("viewer/code/code.css");
  const back = declared(code, ".code-selected", "background");
  for (const [theme, set] of themes()) {
    const syntax = Object.keys(set).filter((k) => k.startsWith("--syntax-"));
    expect(syntax.length, "syntax tokens").toBeGreaterThan(0);
    for (const fore of [declared(code, ".code-view", "color"), "var(--muted-fg)"])
      expectReadable(set, theme, fore, back);
    for (const name of syntax) expectReadable(set, theme, `var(${name})`, back);
  }
});

test("ansi_colours_are_readable_on_errors_and_stderr", () => {
  const notebook = read("viewer/notebook/notebook.css");
  for (const selector of [".nb-error", ".nb-stderr"]) {
    const back = declared(notebook, selector, "background");
    const text = declared(notebook, selector, "color");
    for (const [theme, set] of themes()) {
      const ansi = Object.keys(set).filter((k) => k.startsWith("--ansi-"));
      expect(ansi, "16 colours").toHaveLength(16);
      expectReadable(set, `${theme} ${selector}`, text, back);
      for (const name of ansi) expectReadable(set, `${theme} ${selector}`, `var(${name})`, back);
    }
  }
});
