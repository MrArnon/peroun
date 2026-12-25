import type { Token } from "./tokenize";

export type PrismToken =
  string | { type: string; content: PrismToken | PrismToken[]; alias?: string | string[] };

const GROUPS: [string, string[]][] = [
  ["keyword", ["keyword", "builtin"]],
  ["string", ["string", "char", "template-string", "regex", "url"]],
  ["comment", ["comment", "prolog", "doctype", "cdata"]],
  ["number", ["number"]],
  ["function", ["function", "function-definition", "method"]],
  ["type", ["class-name", "namespace", "maybe-class-name"]],
  ["constant", ["constant", "boolean", "symbol"]],
  ["tag", ["tag", "selector", "attr-name"]],
  ["punctuation", ["punctuation", "operator"]],
];

const CLASS = new Map(GROUPS.flatMap(([name, types]) => types.map((t) => [t, name] as const)));

export const SYNTAX_CLASSES: readonly string[] = GROUPS.map(([name]) => name);

function classOf(token: Exclude<PrismToken, string>): string | null {
  const own = CLASS.get(token.type);
  if (own) return own;
  const aliases = typeof token.alias === "string" ? [token.alias] : (token.alias ?? []);
  for (const alias of aliases) {
    const found = CLASS.get(alias);
    if (found) return found;
  }
  return null;
}

export function flatten(stream: PrismToken[]): Token[][] {
  const lines: Token[][] = [[]];
  const add = (text: string, type: string | null) => {
    const parts = text.split("\n");
    parts.forEach((part, i) => {
      if (i > 0) lines.push([]);
      if (!part) return;
      const line = lines[lines.length - 1];
      const last = line[line.length - 1];
      if (last && last.type === type) last.text += part;
      else line.push({ text: part, type });
    });
  };
  const walk = (node: PrismToken | PrismToken[], outer: string | null) => {
    if (typeof node === "string") add(node, outer);
    else if (Array.isArray(node)) for (const child of node) walk(child, outer);
    else walk(node.content, classOf(node) ?? outer);
  };
  walk(stream, null);
  return lines;
}
