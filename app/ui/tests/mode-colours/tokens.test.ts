// @vitest-environment node
// @ts-expect-error the UI's types leave out Node.js
import { readFileSync } from "node:fs";
import { expect, test } from "vitest";

// App.css and the files its rules moved to.
const css: string = [
  "workspace/panes.css",
  "App.css",
  "chat/composer-extras.css",
  "chat/tool-card.css",
]
  .map((f) => readFileSync(new URL(`../../src/${f}`, import.meta.url), "utf8"))
  .join("\n")
  .replace(/\/\*[\s\S]*?\*\//g, "");

type Rule = { selector: string; body: string; at: string[] };

function parse(text: string, at: string[] = []): Rule[] {
  const out: Rule[] = [];
  let i = 0;
  while (i < text.length) {
    const open = text.indexOf("{", i);
    if (open < 0) break;
    const head = text.slice(i, open).replace(/^[\s;]*/, "");
    const prelude = head.slice(head.lastIndexOf(";") + 1).trim();
    let depth = 0;
    let close = open;
    for (; close < text.length; close++) {
      if (text[close] === "{") depth++;
      else if (text[close] === "}" && --depth === 0) break;
    }
    const inner = text.slice(open + 1, close);
    if (prelude.startsWith("@")) out.push(...parse(inner, [...at, prelude]));
    else out.push({ selector: prelude.replace(/\s+/g, " "), body: inner, at });
    i = close + 1;
  }
  return out;
}

const rules = parse(css);

function decls(body: string): [string, string][] {
  return [...body.matchAll(/([\w-]+)\s*:\s*([^;]+);?/g)].map((m) => [m[1], m[2].trim()]);
}

function tokens(selector: RegExp): Record<string, string> {
  const out: Record<string, string> = {};
  for (const r of rules.filter((r) => r.at.length === 0 && selector.test(r.selector))) {
    for (const [k, v] of decls(r.body)) out[k] = v;
  }
  return out;
}

const norm = (v: string) => v.replace(/\s+/g, " ").replace(/\(\s+/g, "(").replace(/\s+\)/g, ")");
const sel = (mode: string) => new RegExp(`\\.composer\\[data-mode=["']${mode}["']\\]`);
const modeRules = (mode: string) => rules.filter((r) => sel(mode).test(r.selector));
const valuesOf = (rs: Rule[], prop: string) =>
  rs.flatMap((r) =>
    decls(r.body)
      .filter(([k]) => k === prop)
      .map(([, v]) => norm(v)),
  );
const tintPercent = (v: string) =>
  v.match(/^color-mix\(in srgb, ?var\(--mode-color\) (\d+(?:\.\d+)?)%, ?transparent\)$/i)?.[1];

test("tokens_in_both_themes", () => {
  const light = tokens(/^:root$/);
  const dark = tokens(/^:root\[data-theme=["']dark["']\]$/);
  const want = {
    light: { "--mode-plan": "#005fb8", "--mode-auto": "#c6613f", "--mode-bypass": "#ce1f3c" },
    dark: { "--mode-plan": "#2b8fed", "--mode-auto": "#c6613f", "--mode-bypass": "#f84e5d" },
  };
  for (const [theme, set] of [
    ["light", light],
    ["dark", dark],
  ] as const) {
    for (const [name, value] of Object.entries(want[theme])) {
      expect(set[name]?.toLowerCase(), `${theme} ${name}`).toBe(value);
    }
  }
});

test("mode_rules", () => {
  const colours: Record<string, string> = {
    plan: "var(--mode-plan)",
    acceptEdits: "var(--fg)",
    auto: "var(--mode-auto)",
    bypassPermissions: "var(--mode-bypass)",
  };
  for (const [mode, colour] of Object.entries(colours)) {
    expect(valuesOf(modeRules(mode), "--mode-color"), mode).toContain(colour);
  }

  const tints = (mode: string) => valuesOf(modeRules(mode), "--mode-tint").map(tintPercent);
  expect(tints("plan")).toContain("18");
  expect(tints("bypassPermissions")).toContain("16");
  for (const v of valuesOf(modeRules("auto"), "--mode-tint")) {
    expect(v === "transparent" || tintPercent(v) === "0", `auto tint ${v}`).toBe(true);
  }

  const accept = modeRules("acceptEdits");
  const darkAccept = accept.filter((r) => /data-theme=["']dark["']/.test(r.selector));
  const lightAccept = accept.filter((r) => !darkAccept.includes(r));
  expect(valuesOf(lightAccept, "--mode-tint").map(tintPercent)).toContain("7");
  expect(valuesOf(darkAccept, "--mode-tint").map(tintPercent)).toContain("10");

  for (const mode of ["default", "dontAsk"]) {
    expect(
      rules.filter((r) => new RegExp(`data-mode=["']${mode}["']`).test(r.selector)),
      mode,
    ).toEqual([]);
  }
});

test("focus_and_rest", () => {
  const box = rules.filter((r) => r.selector.includes(".composer-box"));
  const focus = box.filter((r) => /\.composer-box:focus-within/.test(r.selector));
  const usesMode = (r: Rule, prop: RegExp) =>
    decls(r.body).some(([k, v]) => prop.test(k) && /var\(--mode-color\)/.test(v));
  expect(
    focus.some(
      (r) => usesMode(r, /^border(-color)?$/) && usesMode(r, /^(box-shadow|outline(-color)?)$/),
    ),
    "focus-within border and ring in var(--mode-color)",
  ).toBe(true);

  const rest = box.filter(
    (r) => !r.selector.includes(":focus") && !r.at.some((a) => /prefers-contrast/.test(a)),
  );
  const mixed = /color-mix\(in srgb, ?var\(--mode-color\) 30%, ?var\(--surface-2-bg\)\)/;
  expect(
    rest.some((r) =>
      decls(r.body).some(([k, v]) => /^border(-color)?$/.test(k) && mixed.test(norm(v))),
    ),
    "resting border mixes the mode colour 30% into --surface-2-bg",
  ).toBe(true);
  expect(
    rest.some((r) =>
      decls(r.body).some(([k, v]) => /^background/.test(k) && v.includes("--mode-tint")),
    ),
    "box background takes the tint",
  ).toBe(true);

  const pill = rules.filter((r) => r.selector.includes(".mode-pill") && r.at.length === 0);
  expect(
    pill.some((r) =>
      decls(r.body).some(([k, v]) => /^border(-color)?$/.test(k) && /var\(--mode-color\)/.test(v)),
    ),
    "pill border in var(--mode-color)",
  ).toBe(true);
  expect(
    pill.some((r) =>
      decls(r.body).some(([k, v]) => /^background/.test(k) && v.includes("--mode-tint")),
    ),
    "pill background takes the tint",
  ).toBe(true);
});

test("media_rules", () => {
  const within = (media: RegExp) => rules.filter((r) => r.at.some((a) => media.test(a)));

  const more = within(/@media[^{]*prefers-contrast\s*:\s*more/);
  expect(more.length, "prefers-contrast: more rules").toBeGreaterThan(0);
  expect(
    more.some(
      (r) =>
        r.selector.includes(".composer-box") &&
        decls(r.body).some(
          ([k, v]) =>
            /^border(-color)?$/.test(k) &&
            /^var\(--mode-color\)$/.test(norm(v).split(" ").pop() ?? ""),
        ),
    ),
    "more contrast uses the full mode colour on the box edge",
  ).toBe(true);

  const forced = within(/@media[^{]*forced-colors\s*:\s*active/);
  expect(forced.length, "forced-colors: active rules").toBeGreaterThan(0);
  expect(
    forced.some(
      (r) =>
        /\.composer|\.mode-pill/.test(r.selector) &&
        /--mode-|data-mode/.test(`${r.selector}${r.body}`),
    ),
    "forced colours touch the mode colour",
  ).toBe(true);
});

function compoundsNaming(selector: string, needle: string): string[] {
  const depth: number[] = [];
  let d = 0;
  for (const ch of selector) {
    if (ch === ")") d--;
    depth.push(d);
    if (ch === "(") d++;
  }
  const out: string[] = [];
  for (let p = selector.indexOf(needle); p >= 0; p = selector.indexOf(needle, p + 1)) {
    let q = p - 1;
    while (q >= 0 && !(depth[q] === 0 && /[\s>+~,]/.test(selector[q]))) q--;
    out.push(selector.slice(q + 1, p + needle.length));
  }
  return out;
}

test("colour_stays_on_the_composer", () => {
  const isRoot = (s: string) =>
    s.split(",").every((part) => /^:root(\[[^\]]*\]|:not\([^)]*\))*$/.test(part.trim()));
  const using = rules.filter((r) => r.body.includes("--mode-") && !isRoot(r.selector));
  expect(using.length).toBeGreaterThan(0);
  for (const r of using) {
    expect(r.selector, `${r.selector} uses --mode-`).toMatch(/\.composer|\.mode-pill/);
  }
  for (const r of rules.filter((r) => r.selector.includes("data-mode"))) {
    for (const compound of compoundsNaming(r.selector, "[data-mode")) {
      expect(compound, r.selector).toMatch(/^(\.composer|\.mode-pill)(?![\w-])/);
    }
  }
});
