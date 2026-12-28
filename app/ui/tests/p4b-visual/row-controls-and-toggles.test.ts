// @vitest-environment node
// @ts-expect-error the UI's types leave out Node.js
import { readFileSync } from "node:fs";
import { expect, test } from "vitest";

const read = (path: string): string =>
  readFileSync(new URL(`../../src/${path}`, import.meta.url), "utf8").replace(
    /\/\*[\s\S]*?\*\//g,
    "",
  );

// The last declaration of `prop` in a rule whose selector list names `selector`.
function declared(css: string, selector: string, prop: string): string | undefined {
  let found: string | undefined;
  for (const rule of css.matchAll(/([^{}]+)\{([^{}]*)\}/g)) {
    if (
      !rule[1]
        .split(",")
        .map((s) => s.trim())
        .includes(selector)
    )
      continue;
    const m = rule[2].match(new RegExp(`(?:^|;)\\s*${prop}\\s*:\\s*([^;]+)`));
    if (m) found = m[1].trim();
  }
  return found;
}

function tokens(body: string): Record<string, string> {
  const out: Record<string, string> = {};
  for (const m of body.matchAll(/(--[\w-]+)\s*:\s*([^;]+);?/g)) out[m[1]] = m[2].trim();
  return out;
}

function luminance(hex: string): number {
  const [r, g, b] = [1, 3, 5].map((i) => {
    const s = parseInt(hex.slice(i, i + 2), 16) / 255;
    return s <= 0.03928 ? s / 12.92 : ((s + 0.055) / 1.055) ** 2.4;
  });
  return 0.2126 * r + 0.7152 * g + 0.0722 * b;
}

const contrast = (a: string, b: string) => {
  const [hi, lo] = [luminance(a), luminance(b)].sort((x, y) => y - x);
  return (hi + 0.05) / (lo + 0.05);
};

// In a side-by-side diff a wrapped row is several lines tall; stretched, the buttons filled it.
test("change and comment buttons keep their height in a wrapped row", () => {
  const code = read("viewer/code/code.css");
  expect(declared(code, ".code-run-actions", "align-self")).toBe("flex-start");
  expect(declared(code, ".code-view .code-note-button", "align-self")).toBe("flex-start");
});

test("the table's Filter and SQL toggles look pressed while on, readable in both themes", () => {
  const table = read("viewer/table/table.css");
  const on = '.tv-actions .toolbar-button[aria-pressed="true"]';
  const bg = declared(table, on, "background");
  const fg = declared(table, on, "color");
  expect(bg).toBe("var(--accent-bg)");
  expect(fg).toBe("var(--accent-fg)");
  const app = read("App.css");
  const light = app.match(/(?:^|\})\s*:root\s*\{([^}]*)\}/)?.[1] ?? "";
  const dark = app.match(/:root\[data-theme="dark"\]\s*\{([^}]*)\}/)?.[1] ?? "";
  for (const set of [tokens(light), { ...tokens(light), ...tokens(dark) }]) {
    const pair = [set["--accent-bg"], set["--accent-fg"]];
    for (const c of pair) expect(c).toMatch(/^#[0-9a-f]{6}$/i);
    expect(contrast(pair[0], pair[1])).toBeGreaterThanOrEqual(4.5);
  }
});
