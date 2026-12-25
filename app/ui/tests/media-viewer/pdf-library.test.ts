// @ts-expect-error the UI's types leave out Node.js
import { readFileSync } from "node:fs";
// @ts-expect-error the UI's types leave out Node.js
import { fileURLToPath } from "node:url";
import { expect, test } from "vitest";

// Built from the string: Vite rewrites `new URL("…", import.meta.url)` into an asset URL.
const HERE: string = import.meta.url;
const SRC = new URL(HERE.replace(/tests\/media-viewer\/[^/]+$/, "src/"));
const source = (rel: string): string => readFileSync(fileURLToPath(new URL(rel, SRC)), "utf8");

const withoutComments = (text: string) =>
  text.replace(/\/\*[\s\S]*?\*\//g, "").replace(/(^|[^:"'`])\/\/.*$/gm, "$1");

test("pdf_library_gets_bytes_and_safe_options", async () => {
  const text = withoutComments(source("viewer/pdf/library.ts"));
  const calls = [...text.matchAll(/getDocument\s*\(\s*(\{[\s\S]*?\})\s*\)/g)].map((m) => m[1]);
  expect(calls.length).toBeGreaterThan(0);
  for (const arg of calls) {
    expect(arg).toMatch(/\bdata\b/);
    expect(arg).toMatch(/\.\.\.\s*PDF_OPTIONS\b/);
    expect(arg).not.toMatch(/\burl\b/i);
  }
  expect(text).not.toMatch(/\burl\s*:/);
  expect(text).not.toMatch(/cMapUrl|standardFontDataUrl|rendererSrc/);
  expect(text).not.toMatch(/annotation[-_ ]?layer/i);

  const { PDF_OPTIONS } = await import("../../src/viewer/pdf/library");
  expect(PDF_OPTIONS).toMatchObject({
    enableXfa: false,
    disableAutoFetch: true,
    disableStream: true,
    useSystemFonts: true,
    useWasm: false,
    iccUrl: null,
    useWorkerFetch: true,
  });
  for (const key of ["data", "url", "cMapUrl", "standardFontDataUrl"])
    expect(Object.keys(PDF_OPTIONS)).not.toContain(key);
  const wasmUrl = PDF_OPTIONS.wasmUrl;
  expect(typeof wasmUrl).toBe("string");
  expect(wasmUrl as string).toMatch(/\/$/);
  const resolved = new URL(wasmUrl as string, window.location.href);
  expect(resolved.origin).toBe(window.location.origin);
  expect(resolved.pathname).toMatch(/assets\/pdf-decoders\/$/);
});
