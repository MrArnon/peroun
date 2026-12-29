// @ts-expect-error the UI's types leave out Node.js
import { existsSync, readdirSync, readFileSync, statSync } from "node:fs";
// @ts-expect-error the UI's types leave out Node.js
import { fileURLToPath } from "node:url";

export const ROOT: string = fileURLToPath(new URL("../../../../", import.meta.url));
export const SRC = `${ROOT}app/ui/src/`;

export const read = (rel: string): string => readFileSync(`${ROOT}${rel}`, "utf8");
export const readIfThere = (rel: string): string | null =>
  existsSync(`${ROOT}${rel}`) ? readFileSync(`${ROOT}${rel}`, "utf8") : null;

// Every .ts and .tsx file under app/ui/src, relative to it.
export const sources = (dir = ""): string[] => {
  const out: string[] = [];
  for (const name of readdirSync(`${SRC}${dir}`) as string[]) {
    const rel = `${dir}${name}`;
    if (statSync(`${SRC}${rel}`).isDirectory()) out.push(...sources(`${rel}/`));
    else if (/\.tsx?$/.test(name) && !name.endsWith(".d.ts")) out.push(rel);
  }
  return out;
};

const STATIC = /(?:^|\n)\s*(?:import|export)\s+(type\s+)?(?:[^;'"]*?\s+from\s+)?["']([^"']+)["']/g;

const resolve = (from: string, spec: string): string | null => {
  if (!spec.startsWith(".")) return null;
  const parts: string[] = [];
  for (const part of `${from.slice(0, from.lastIndexOf("/") + 1)}${spec}`.split("/")) {
    if (part === "..") parts.pop();
    else if (part !== "." && part !== "") parts.push(part);
  }
  const base = parts.join("/");
  for (const rel of [base, `${base}.ts`, `${base}.tsx`, `${base}/index.ts`, `${base}/index.tsx`]) {
    if (/\.tsx?$/.test(rel) && existsSync(`${SRC}${rel}`)) return rel;
  }
  return null;
};

// The modules main.tsx reaches through static imports, type-only imports left out.
export const staticGraph = (entry = "main.tsx"): Set<string> => {
  const seen = new Set<string>();
  const todo = [entry];
  while (todo.length > 0) {
    const rel = todo.pop() as string;
    if (seen.has(rel)) continue;
    seen.add(rel);
    const text = readFileSync(`${SRC}${rel}`, "utf8").replace(/\/\*[\s\S]*?\*\//g, "");
    for (const m of text.matchAll(STATIC)) {
      if (m[1]) continue;
      const next = resolve(rel, m[2] as string);
      if (next) todo.push(next);
    }
  }
  return seen;
};
