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

const staticImport = (name: string) =>
  new RegExp(`^\\s*(?:import|export)\\s[^;]*?from\\s+["'][^"']*${name}(?:\\.tsx?)?["']`, "m");
const bareImport = (name: string) =>
  new RegExp(`^\\s*import\\s+["'][^"']*${name}(?:\\.tsx?)?["']`, "m");

test("code_view_is_lazy", () => {
  expect(read("viewer/kinds.ts")).toMatch(
    /code\s*:\s*lazy\(\s*\(\)\s*=>\s*import\(\s*["']\.\/code\/CodeView(?:\.tsx)?["']\s*\)\s*\)/,
  );
  const viewerView = read("viewer/ViewerView.tsx");
  expect(viewerView).not.toMatch(staticImport("code/CodeView"));
  for (const { path, text } of sources()) {
    expect(text, path).not.toMatch(staticImport("code/CodeView"));
    expect(text, path).not.toMatch(bareImport("code/CodeView"));
    expect(text, path).not.toMatch(staticImport("codeTokens"));
    expect(text, path).not.toMatch(bareImport("codeTokens"));
    if (path !== "viewer/tokens/tokenize.ts" && path !== "viewer/tokens/codeTokens.ts") {
      expect(text, path).not.toMatch(/codeTokens/);
    }
  }
  expect(read("viewer/tokens/tokenize.ts")).toMatch(
    /new Worker\(\s*new URL\(\s*["']\.\/codeTokens\.ts["']\s*,\s*import\.meta\.url\s*\)\s*,\s*\{\s*type:\s*["']module["']\s*,?\s*\}\s*\)/,
  );

  const budget = (name: string) =>
    JSON.parse(readFileSync(new URL(`../../lazy-chunks.d/${name}.json`, import.meta.url), "utf8"));
  expect(budget("CodeView")).toEqual({ kb: 14 });
  expect(budget("codeTokens")).toEqual({ kb: 34 });
});
