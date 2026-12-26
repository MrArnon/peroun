// @vitest-environment node
// @ts-expect-error the UI's types leave out Node.js
import { readdirSync, readFileSync } from "node:fs";
import { expect, test } from "vitest";

const srcUrl = new URL("../../src/", import.meta.url);
const read = (path: string): string => readFileSync(new URL(path, srcUrl), "utf8");

const sources = (): { path: string; text: string }[] =>
  (readdirSync(srcUrl, { recursive: true }) as string[])
    .map((path) => path.replaceAll("\\", "/"))
    .filter((path) => /\.(ts|tsx)$/.test(path))
    .map((path) => ({ path, text: read(path) }));

// Type-only imports leave nothing in the bundle.
const staticImport = (name: string) =>
  new RegExp(`^\\s*(?:import|export)\\s(?!type\\s)[^;]*?from\\s+["']${name}["']`, "m");
const bareImport = (name: string) => new RegExp(`^\\s*import\\s+["']${name}["']`, "m");
const dynamicImport = (name: string) => new RegExp(`import\\(\\s*["']${name}["']\\s*\\)`);

test("editor_is_lazy", () => {
  const kinds = read("viewer/editing.ts");
  expect(kinds).toMatch(
    /EDITOR\b[\s\S]*?=\s*lazy\b[\s\S]*?import\(\s*["']\.\.\/editor\/EditorView(?:\.tsx)?["']\s*\)/,
  );
  expect(kinds).not.toMatch(staticImport("\\.\\./editor/EditorView(?:\\.tsx)?"));

  const editorView = read("editor/EditorView.tsx");
  expect(editorView).toMatch(dynamicImport("\\./library(?:\\.ts)?"));
  expect(editorView).not.toMatch(staticImport("\\./library(?:\\.ts)?"));
  expect(editorView).not.toMatch(bareImport("\\./library(?:\\.ts)?"));

  const outside = sources().filter(({ path }) => !path.startsWith("editor/"));
  expect(outside.length).toBeGreaterThan(0);
  for (const { path, text } of outside) {
    expect(text, path).not.toMatch(staticImport("@codemirror/[^\"']+"));
    expect(text, path).not.toMatch(bareImport("@codemirror/[^\"']+"));
    expect(text, path).not.toMatch(dynamicImport("@codemirror/[^\"']+"));
    expect(text, path).not.toMatch(/editor\/library/);
  }
});
