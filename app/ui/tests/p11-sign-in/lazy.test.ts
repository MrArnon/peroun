// @ts-expect-error the UI's types leave out Node.js
import { existsSync, readdirSync, readFileSync, statSync } from "node:fs";
// @ts-expect-error the UI's types leave out Node.js
import { fileURLToPath } from "node:url";
import { expect, test } from "vitest";

const src: string = fileURLToPath(new URL("../../src/", import.meta.url));

const files = (dir: string): string[] =>
  (readdirSync(`${src}${dir}`) as string[]).flatMap((name) => {
    const rel = dir ? `${dir}/${name}` : name;
    if (statSync(`${src}${rel}`).isDirectory()) return files(rel);
    return /\.tsx?$/.test(name) ? [rel] : [];
  });

// A value import of the guide: anything but `import type` and `import { type … }` lists.
const STATIC =
  /(?:^|\n)\s*(?:import|export)\s+(?!type\s)([^;'"]*?)\s*from\s*["'][^"']*SignInGuide(?:\.tsx)?["']/g;
const LAZY = /\blazy\(\s*\(\)\s*=>\s*import\(\s*["']\.\/SignInGuide(?:\.tsx)?["']\s*\)/;

test("the_guide_is_lazy", () => {
  expect(existsSync(`${src}profiles/SignInGuide.tsx`)).toBe(true);
  const sign = readFileSync(`${src}profiles/AccountSignIn.tsx`, "utf8");
  expect(sign).toMatch(LAZY);

  const leaks: string[] = [];
  for (const file of files("")) {
    if (file === "profiles/SignInGuide.tsx") continue;
    for (const m of readFileSync(`${src}${file}`, "utf8").matchAll(STATIC)) {
      const names = (m[1] ?? "")
        .replace(/[{}]/g, "")
        .split(",")
        .map((s: string) => s.trim());
      if (m[1]?.startsWith("{") && names.every((s: string) => s === "" || s.startsWith("type ")))
        continue;
      leaks.push(file);
    }
  }
  expect(leaks, "only lazy() loads the guide").toEqual([]);
});
