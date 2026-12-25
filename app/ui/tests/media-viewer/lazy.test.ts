// @ts-expect-error the UI's types leave out Node.js
import { readdirSync, readFileSync } from "node:fs";
// @ts-expect-error the UI's types leave out Node.js
import { fileURLToPath } from "node:url";
import { expect, test } from "vitest";

// Built from the string: Vite rewrites `new URL("…", import.meta.url)` into an asset URL.
const HERE: string = import.meta.url;
const SRC = new URL(HERE.replace(/tests\/media-viewer\/[^/]+$/, "src/"));
const source = (rel: string): string => readFileSync(fileURLToPath(new URL(rel, SRC)), "utf8");

const sourceFiles = (): string[] =>
  (readdirSync(fileURLToPath(SRC), { recursive: true }) as string[])
    .map((rel) => rel.replace(/\\/g, "/"))
    .filter((rel) => /\.(ts|tsx|mts|js|mjs)$/.test(rel));

const staticImportOf = (spec: string) =>
  new RegExp(
    `(?:^|\\n)\\s*(?:import(?!\\s+type\\b)|export)\\b[^;]*?from\\s*["']${spec}["']` +
      `|(?:^|\\n)\\s*import\\s*["']${spec}["']`,
  );

test("pdf_library_is_lazy", () => {
  const view = source("viewer/pdf/PdfView.tsx");
  expect(view).toMatch(/import\(\s*["']\.\/library(\.ts)?["']\s*\)/);
  expect(view).not.toMatch(staticImportOf("\\./library(?:\\.ts)?"));

  const library = source("viewer/pdf/library.ts");
  expect(library).toMatch(/import\(\s*["']pdfjs-dist[^"']*["']\s*\)/);
  // Only the worker's file URL may be a static import there.
  expect(library).not.toMatch(staticImportOf("pdfjs-dist(?![^\"']*\\?url)[^\"']*"));

  const pdfjs = /(?:from\s*|import\s*\(\s*|import\s+|require\s*\(\s*)["']pdfjs-dist/;
  const others = sourceFiles().filter((rel) => rel !== "viewer/pdf/library.ts");
  expect(others.length).toBeGreaterThan(10);
  for (const rel of others) expect(pdfjs.test(source(rel)), rel).toBe(false);
});

test("image_and_pdf_views_are_lazy", () => {
  const kinds = source("viewer/kinds.ts");
  expect(kinds).toMatch(
    /\bimage\s*:\s*lazy\(\s*\(\)\s*=>\s*import\(\s*["']\.\/image\/ImageView(\.tsx)?["']\s*\)\s*\)/,
  );
  expect(kinds).toMatch(
    /\bpdf\s*:\s*lazy\(\s*\(\)\s*=>\s*import\(\s*["']\.\/pdf\/PdfView(\.tsx)?["']\s*\)\s*\)/,
  );
  for (const rel of sourceFiles()) {
    if (rel.startsWith("viewer/image/") || rel.startsWith("viewer/pdf/")) continue;
    const text = source(rel);
    expect(text, rel).not.toMatch(staticImportOf("[^\"']*image/ImageView(?:\\.tsx)?"));
    expect(text, rel).not.toMatch(staticImportOf("[^\"']*pdf/PdfView(?:\\.tsx)?"));
  }
});
