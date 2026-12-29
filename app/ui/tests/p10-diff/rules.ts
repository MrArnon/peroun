// @ts-expect-error the UI's types leave out Node.js
import { readFileSync } from "node:fs";

export const diffCss = (): string =>
  readFileSync(new URL("../../src/ui/diff.css", import.meta.url), "utf8").replace(
    /\/\*[\s\S]*?\*\//g,
    "",
  );

export type Rule = { selectors: string[]; body: string };

export function rules(css: string): Rule[] {
  return [...css.matchAll(/([^{}]+)\{([^{}]*)\}/g)].map((m) => ({
    selectors: m[1].split(",").map((s) => s.trim().replace(/\s+/g, " ")),
    body: m[2],
  }));
}

export function declared(body: string, property: string): string[] {
  const out: string[] = [];
  for (const m of body.matchAll(/([\w-]+)\s*:\s*([^;]+);?/g)) {
    if (m[1].trim() === property) out.push(m[2].trim());
  }
  return out;
}

export const compact = (value: string): string =>
  value
    .replace(/\s+/g, " ")
    .replace(/\s*([(),])\s*/g, "$1")
    .trim();
