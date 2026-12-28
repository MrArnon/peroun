// @ts-expect-error the UI's types leave out Node.js
import { readdirSync, readFileSync } from "node:fs";
// @ts-expect-error the UI's types leave out Node.js
import { fileURLToPath } from "node:url";

export type Rule = { selector: string; body: string; at: string[]; file: string };

const srcUrl = new URL("../../src/", import.meta.url);

const strip = (text: string) => text.replace(/\/\*[\s\S]*?\*\//g, "");

function parse(text: string, file: string, at: string[] = []): Rule[] {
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
    if (prelude.startsWith("@")) out.push(...parse(inner, file, [...at, prelude]));
    else out.push({ selector: prelude.replace(/\s+/g, " "), body: inner, at, file });
    i = close + 1;
  }
  return out;
}

// Vitest turns imported CSS into an empty module, so every stylesheet is read as text.
export function cssFiles(): string[] {
  const dir: string = fileURLToPath(srcUrl);
  return (readdirSync(dir, { recursive: true }) as string[])
    .map((f) => String(f).replace(/\\/g, "/"))
    .filter((f) => f.endsWith(".css") && !f.startsWith("demo/"))
    .sort();
}

export function allRules(): Rule[] {
  return cssFiles().flatMap((f) =>
    parse(strip(readFileSync(fileURLToPath(new URL(f, srcUrl)), "utf8") as string), f),
  );
}

export function decls(body: string): [string, string][] {
  return [...body.matchAll(/([\w-]+)\s*:\s*([^;]+);?/g)].map((m) => [
    m[1].toLowerCase(),
    m[2].trim().replace(/\s+/g, " "),
  ]);
}

export const selectors = (r: Rule) =>
  r.selector
    .split(",")
    .map((s) => s.trim())
    .filter(Boolean);

// Whether one of the rule's selectors matches the element; rules for pseudo-elements,
// keyframes and selectors jsdom cannot read are left out.
export function ruleMatches(r: Rule, el: Element): boolean {
  if (r.at.some((a) => /^@(?:keyframes|font-face|page)/i.test(a))) return false;
  return selectors(r).some((s) => {
    if (/::|:(?:before|after|placeholder|selection)\b/.test(s)) return false;
    try {
      return el.matches(s);
    } catch {
      return false;
    }
  });
}

export const valuesFor = (rules: Rule[], prop: string) =>
  rules.flatMap((r) =>
    decls(r.body)
      .filter(([k]) => k === prop)
      .map(([, v]) => v),
  );

// Rules whose selector list names the selector exactly.
export const rulesFor = (rules: Rule[], selector: string) =>
  rules.filter((r) => selectors(r).includes(selector));

export const isPrint = (r: Rule) => r.at.some((a) => /^@media\b[^{]*\bprint\b/i.test(a));
