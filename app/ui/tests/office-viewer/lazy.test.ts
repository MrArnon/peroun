// @ts-expect-error the UI's types leave out Node.js
import { readdirSync, readFileSync } from "node:fs";
// @ts-expect-error the UI's types leave out Node.js
import { fileURLToPath } from "node:url";
import { expect, test, vi } from "vitest";
import { VIEWS } from "../../src/viewer/kinds";

vi.mock("../../src/viewer/viewerApi", async (importOriginal) => ({
  ...(await importOriginal<typeof import("../../src/viewer/viewerApi")>()),
  viewerBytes: vi.fn(),
  slidesRead: vi.fn(),
}));
vi.mock("../../src/api", async (importOriginal) => ({
  ...(await importOriginal<typeof import("../../src/api")>()),
  viewerOpenDefault: vi.fn(),
}));
vi.mock("../../src/viewer/office/docxLibrary", async (importOriginal) => ({
  ...(await importOriginal<typeof import("../../src/viewer/office/docxLibrary")>()),
  renderDocx: vi.fn(),
}));

const srcDir: string = fileURLToPath(
  import.meta.url.replace(/tests\/office-viewer\/[^/]+$/, "src/"),
);

const sources: [string, string][] = (readdirSync(srcDir, { recursive: true }) as string[])
  .map((p: string) => p.replaceAll("\\", "/"))
  .filter((p: string) => /\.(?:tsx?|jsx?|mjs)$/.test(p))
  .map((p: string) => [p, readFileSync(`${srcDir}${p}`, "utf8")]);

function staticImport(spec: string): RegExp {
  const s = `["']${spec}["']`;
  return new RegExp(
    `(?:^|\\n)\\s*(?:import(?!\\s+type\\b)|export(?!\\s+type\\b))\\b[^;]*?from\\s*${s}` +
      `|(?:^|\\n)\\s*import\\s*${s}|require\\(\\s*${s}\\s*\\)`,
  );
}

const dynamicImport = (spec: string) => new RegExp(`import\\(\\s*["']${spec}["']\\s*\\)`);

const LIBRARY = "docx-preview(?:/[^\"']*)?";

test("docx_library_is_lazy", () => {
  const library = sources.find(([p]) => p === "viewer/office/docxLibrary.ts");
  expect(library, "viewer/office/docxLibrary.ts").toBeDefined();
  const text = (library as [string, string])[1];
  expect(text).toMatch(dynamicImport(LIBRARY));
  expect(text).not.toMatch(staticImport(LIBRARY));
  for (const [path, body] of sources) {
    if (path === "viewer/office/docxLibrary.ts") continue;
    expect(body, path).not.toMatch(staticImport(LIBRARY));
    expect(body, path).not.toMatch(dynamicImport(LIBRARY));
  }
});

test("office_views_are_lazy", () => {
  const lazy = Symbol.for("react.lazy");
  expect((VIEWS.docx as unknown as { $$typeof: symbol }).$$typeof).toBe(lazy);
  expect((VIEWS.pptx as unknown as { $$typeof: symbol }).$$typeof).toBe(lazy);
  const kinds = sources.find(([p]) => p === "viewer/kinds.ts");
  expect(kinds, "viewer/kinds.ts").toBeDefined();
  for (const view of ["DocxView", "PptxView"]) {
    const spec = `\\./office/${view}(?:\\.tsx?|\\.js)?`;
    expect((kinds as [string, string])[1]).toMatch(dynamicImport(spec));
    const anywhere = `[^"']*office/${view}(?:\\.tsx?|\\.js)?`;
    for (const [path, body] of sources) {
      if (path === `viewer/office/${view}.tsx`) continue;
      expect(body, path).not.toMatch(staticImport(anywhere));
    }
  }
});
