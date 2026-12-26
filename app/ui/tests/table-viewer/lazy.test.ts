// @vitest-environment node
// @ts-expect-error the UI's types leave out Node.js
import { readdirSync, readFileSync } from "node:fs";
// @ts-expect-error the UI's types leave out Node.js
import { join } from "node:path";
// @ts-expect-error the UI's types leave out Node.js
import { fileURLToPath } from "node:url";
import { expect, test } from "vitest";

const src: string = fileURLToPath(new URL("../../src/", import.meta.url));
const read = (path: string): string => readFileSync(join(src, path), "utf8");

test("table_view_is_lazy", () => {
  const kinds = read("viewer/kinds.ts");
  expect(kinds).toMatch(/table\s*:\s*lazy\(\s*\(\)\s*=>\s*import\(\s*["']\.\/table\/TableView["']/);
  expect(kinds).not.toMatch(/from\s+["']\.\/table\/TableView["']/);

  const dir: string = join(src, "viewer", "table");
  const files: string[] = readdirSync(dir).filter((name: string) => /\.tsx?$/.test(name));
  expect(files).toContain("TableView.tsx");
  const values: string[] = [];
  for (const name of files) {
    const text: string = readFileSync(join(dir, name), "utf8");
    const all = text.match(/from\s+["']react-virtuoso["']/g) ?? [];
    const named = [
      ...text.matchAll(/import\s+(type\s+)?\{([^}]*)\}\s*from\s*["']react-virtuoso["']/g),
    ];
    expect(named, `${name} imports react-virtuoso only by name`).toHaveLength(all.length);
    expect(text, `${name} loads react-virtuoso only statically`).not.toMatch(
      /import\(\s*["']react-virtuoso["']/,
    );
    for (const [, typeOnly, list] of named) {
      if (typeOnly) continue;
      for (const spec of list.split(",").map((s) => s.trim())) {
        if (spec && !spec.startsWith("type ")) values.push(spec);
      }
    }
  }
  expect(values.length).toBeGreaterThan(0);
  expect(new Set(values)).toEqual(new Set(["Virtuoso"]));
});
