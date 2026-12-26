// @vitest-environment node
// @ts-expect-error the UI's types leave out Node.js
import { readFileSync } from "node:fs";
import { expect, test } from "vitest";

const source: string = readFileSync(
  new URL("../../src/viewer/tokens/codeTokens.ts", import.meta.url),
  "utf8",
);

const importsOf = (text: string) =>
  [...text.matchAll(/^\s*import\s+(?!type\s)(?:[^"';]*?\s+from\s+)?["']([^"']+)["']/gm)].map(
    (m) => m[1],
  );

test("worker_never_listens_by_itself", async () => {
  type Flags = { manual?: boolean; disableWorkerMessageHandler?: boolean };
  const global = globalThis as { Prism?: Flags };
  const prism = (): Flags | undefined => global.Prism;
  delete global.Prism;
  await import("../../src/viewer/tokens/prismSetup");
  expect(prism()?.manual).toBe(true);
  expect(prism()?.disableWorkerMessageHandler).toBe(true);

  const imports = importsOf(source);
  expect(imports[0]).toMatch(/^\.\/prismSetup(\.ts)?$/);
  const library = imports.indexOf("prismjs");
  expect(library).toBeGreaterThan(0);
  const grammars = imports
    .map((name, at) => ({ name, at }))
    .filter(({ name }) => name.startsWith("prismjs/components/"));
  expect(grammars.length).toBeGreaterThan(0);
  for (const { at } of grammars) expect(at).toBeGreaterThan(library);
});
