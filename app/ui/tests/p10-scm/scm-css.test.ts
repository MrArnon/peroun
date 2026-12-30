// @vitest-environment node
// @ts-expect-error the UI's types leave out Node.js
import { readdirSync, readFileSync } from "node:fs";
// @ts-expect-error the UI's types leave out Node.js
import { fileURLToPath } from "node:url";
import { expect, test } from "vitest";

const SRC: string = fileURLToPath(new URL("../../src/", import.meta.url));
const read = (relative: string): string =>
  (readFileSync(SRC + relative, "utf8") as string).replace(/\/\*[\s\S]*?\*\//g, "");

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

function declarations(css: string): [string, string][] {
  return css
    .replace(/[{}]/g, ";")
    .split(";")
    .map((d) => d.trim())
    .filter((d) => /^-{0,2}[\w-]+\s*:/.test(d) && !d.startsWith("@"))
    .map((d) => {
      const at = d.indexOf(":");
      return [d.slice(0, at).trim().toLowerCase(), d.slice(at + 1).trim()];
    });
}

function literalColour(prop: string, value: string): boolean {
  if (HEX.test(value) || LITERAL_FN.test(value)) return true;
  if (!COLOUR_PROP.test(prop) && !prop.startsWith("--")) return false;
  const words = value.toLowerCase().split(/[\s,()/]+/);
  return words.some((w) => NAMED.includes(w));
}

function tokensDefinedElsewhere(): Set<string> {
  const names = new Set<string>();
  const files = (readdirSync(SRC, { recursive: true }) as string[])
    .map((f) => f.replace(/\\/g, "/"))
    .filter((f) => f.endsWith(".css") && f !== "changes/scm/scm.css");
  for (const file of files) {
    for (const m of read(file).matchAll(/(--[\w-]+)\s*:/g)) names.add(m[1]);
  }
  return names;
}

test("uses_tokens_in_both_themes", () => {
  const css = read("changes/scm/scm.css");
  expect(css.trim().length).toBeGreaterThan(0);

  const literal = declarations(css).filter(([prop, value]) => literalColour(prop, value));
  expect(literal).toEqual([]);

  const used = [...css.matchAll(/var\(\s*(--[\w-]+)/g)].map((m) => m[1]);
  expect(used.length).toBeGreaterThan(0);
  const defined = tokensDefinedElsewhere();
  const ownNames = new Set([...css.matchAll(/(--[\w-]+)\s*:/g)].map((m) => m[1]));
  const unknown = used.filter((name) => !defined.has(name) && !ownNames.has(name));
  expect(unknown).toEqual([]);
});
