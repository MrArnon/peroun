// @ts-expect-error the UI's types leave out Node.js
import { existsSync, readFileSync } from "node:fs";
// @ts-expect-error the UI's types leave out Node.js
import { fileURLToPath } from "node:url";
import { expect, test } from "vitest";

// The app's CSP does not reach the PDF worker, so the installed worker and decoders are checked.
const HERE: string = import.meta.url;

const PDFJS = [
  HERE.replace(/tests\/media-viewer\/[^/]+$/, "node_modules/pdfjs-dist/"),
  HERE.replace(/app\/ui\/tests\/media-viewer\/[^/]+$/, "node_modules/pdfjs-dist/"),
]
  .map((href) => new URL(href))
  .find((dir) => existsSync(fileURLToPath(dir)));

test("pdf_worker_never_evaluates", () => {
  expect(PDFJS, "pdfjs-dist is installed").toBeDefined();
  const files = [
    "build/pdf.worker.min.mjs",
    "wasm/jbig2_nowasm_fallback.js",
    "wasm/openjpeg_nowasm_fallback.js",
  ];
  for (const rel of files) {
    const text: string = readFileSync(fileURLToPath(new URL(rel, PDFJS)), "utf8");
    expect(text.length, rel).toBeGreaterThan(1_000);
    expect(text.includes("new Function("), rel).toBe(false);
    expect(/new\s+Function\s*\(/.test(text), rel).toBe(false);
    expect(/(?<![\w$])eval\s*\(/.test(text), rel).toBe(false);
  }
});
