import { expect, test } from "vitest";
import { read, staticGraph } from "../interfaces-10/source";

const code = (rel: string): string => read(`app/ui/src/${rel}`).replace(/\/\*[\s\S]*?\*\//g, "");

// A value import of the chooser, static or dynamic; `import type` lists are left out.
const STATIC =
  /(?:^|\n)\s*(?:import|export)\s+(?!type\s)([^;'"]*?)\s*from\s*["'][^"']*SignInChooser(?:\.tsx?)?["']/g;
const DYNAMIC = /\bimport\(\s*["'][^"']*SignInChooser(?:\.tsx?)?["']\s*\)/;

const valueImport = (text: string): boolean => {
  for (const m of text.matchAll(STATIC)) {
    const names = (m[1] ?? "")
      .replace(/[{}]/g, "")
      .split(",")
      .map((s) => s.trim());
    const typesOnly =
      m[1]?.trim().startsWith("{") && names.every((s) => s === "" || s.startsWith("type "));
    if (!typesOnly) return true;
  }
  return DYNAMIC.test(text);
};

test("the_chooser_is_not_in_the_first_chunk", () => {
  const first = [...staticGraph()];
  expect(first, "the walk reaches the app").toContain("App.tsx");
  expect(first).not.toContain("profiles/SignInChooser.tsx");
  for (const lazy of ["profiles/AccountSignIn.tsx", "profiles/SignInGuide.tsx"]) {
    expect(first, `${lazy} stays out of the first chunk`).not.toContain(lazy);
  }
  const importers = first.filter((rel) => valueImport(code(rel)));
  expect(importers, "no first-chunk module imports the chooser").toEqual([]);
});
