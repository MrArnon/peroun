// @ts-expect-error the UI's types leave out Node.js
import { readdirSync, readFileSync } from "node:fs";
// @ts-expect-error the UI's types leave out Node.js
import { fileURLToPath } from "node:url";
import { cleanup } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { forgetEditors, resetMocks } from "../editor/support";
import { openFind, openText, panelOf, queryReplaceField } from "./support";

vi.mock("../../src/api");
vi.mock("../../src/viewer/viewerApi");
vi.mock("../../src/editor/editorApi");
vi.mock("../../src/editor/dirty", { spy: true });
vi.mock("../../src/viewer/tokens/tokenize", async (importOriginal) => ({
  ...(await importOriginal<typeof import("../../src/viewer/tokens/tokenize")>()),
  tokenize: vi.fn(),
}));

beforeEach(resetMocks);

afterEach(() => {
  cleanup();
  forgetEditors();
});

// Vitest turns imported CSS into an empty module, so the files are read as text.
const SRC: string = (fileURLToPath(import.meta.url) as string).replace(
  /tests[\\/]p9-find[\\/][^\\/]+$/,
  "src/",
);
const read = (relative: string): string =>
  (readFileSync(SRC + relative, "utf8") as string).replace(/\/\*[\s\S]*?\*\//g, "");

type Rule = { selector: string; body: string };

function cssRules(css: string): Rule[] {
  const out: Rule[] = [];
  const stack: { prelude: string; body: string }[] = [];
  let buf = "";
  for (const ch of css) {
    if (ch === "{") {
      const cut = buf.lastIndexOf(";");
      const parent = stack[stack.length - 1];
      if (parent) parent.body += buf.slice(0, cut + 1);
      stack.push({ prelude: buf.slice(cut + 1).trim(), body: "" });
      buf = "";
    } else if (ch === "}") {
      const top = stack.pop();
      if (top) {
        top.body += buf;
        const selector = [...stack.map((s) => s.prelude), top.prelude]
          .filter((p) => !p.startsWith("@"))
          .join(" ");
        out.push({ selector, body: top.body });
      }
      buf = "";
    } else {
      buf += ch;
    }
  }
  return out;
}

function declarations(body: string): [string, string][] {
  return body
    .split(";")
    .map((d) => d.trim())
    .filter((d) => d.includes(":"))
    .map((d) => {
      const at = d.indexOf(":");
      return [d.slice(0, at).trim().toLowerCase(), d.slice(at + 1).trim()];
    });
}

const NAMED = [
  "black",
  "white",
  "red",
  "green",
  "blue",
  "yellow",
  "orange",
  "purple",
  "pink",
  "gray",
  "grey",
  "silver",
  "navy",
  "teal",
  "maroon",
  "buttonface",
  "buttontext",
  "buttonborder",
  "canvas",
  "canvastext",
  "field",
  "fieldtext",
  "graytext",
  "highlight",
  "highlighttext",
  "accentcolor",
  "accentcolortext",
];
const COLOUR_PROP = /color|background|border|outline|shadow|fill|stroke|caret|accent|decoration/;
const LITERAL_FN = /(?:^|[^\w-])(?:rgba?|hsla?|hwb|lab|lch|oklab|oklch|color)\(/i;
const HEX = /#[0-9a-f]{3,8}(?![\w-])/i;

function literalColour(prop: string, value: string): boolean {
  if (prop.startsWith("--")) return false;
  if (HEX.test(value) || LITERAL_FN.test(value)) return true;
  if (!COLOUR_PROP.test(prop)) return false;
  const words = value.toLowerCase().split(/[\s,()/]+/);
  return words.some((w) => NAMED.includes(w));
}

function definedTokens(): Set<string> {
  const names = new Set<string>();
  const files = (readdirSync(SRC, { recursive: true }) as string[]).filter((f) =>
    f.endsWith(".css"),
  );
  for (const file of files) {
    for (const m of read(file.replace(/\\/g, "/")).matchAll(/(--[\w-]+)\s*:/g)) names.add(m[1]);
  }
  return names;
}

test("find_bar_uses_tokens_in_both_themes", async () => {
  await openText("alpha one alpha\n");
  const field = await openFind();
  expect(queryReplaceField()).not.toBeNull();
  const panel = panelOf(field);
  const elements = [panel, ...panel.querySelectorAll("*")];
  const classes = new Set(elements.flatMap((el) => [...el.classList]));
  expect(classes.size).toBeGreaterThan(1);

  const escapeRe = (c: string) => c.replace(/[.*+?^${}()|[\]\\]/g, "\\$&");
  const mentions = (selector: string) =>
    [...classes].some((c) => new RegExp(`\\.${escapeRe(c)}(?![\\w-])`).test(selector));
  const rules = cssRules(read("editor/editor.css")).filter((r) => mentions(r.selector));
  expect(rules.length).toBeGreaterThan(0);
  expect(rules.some((r) => /var\(--surface-bg[),\s]/.test(r.body))).toBe(true);

  const tokens = definedTokens();
  for (const rule of rules) {
    for (const [prop, value] of declarations(rule.body)) {
      expect(literalColour(prop, value), `${rule.selector} { ${prop}: ${value} }`).toBe(false);
      for (const m of value.matchAll(/var\(\s*(--[\w-]+)/g)) {
        expect(tokens.has(m[1]), `${rule.selector} uses ${m[1]}`).toBe(true);
      }
    }
  }

  for (const el of elements) {
    const style = el.getAttribute("style") ?? "";
    for (const [prop, value] of declarations(style)) {
      expect(literalColour(prop, value), `inline ${prop}: ${value}`).toBe(false);
    }
  }
});
