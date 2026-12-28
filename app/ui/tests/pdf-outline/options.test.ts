// @ts-expect-error the UI's types leave out Node.js
import { readFileSync } from "node:fs";
// @ts-expect-error the UI's types leave out Node.js
import { fileURLToPath } from "node:url";
import { afterEach, expect, test, vi } from "vitest";

vi.mock("../../src/viewer/viewerApi");

const HERE: string = import.meta.url;
const SRC = new URL(HERE.replace(/tests\/pdf-outline\/[^/]+$/, "src/"));
const source = (rel: string): string => readFileSync(fileURLToPath(new URL(rel, SRC)), "utf8");

const withoutComments = (text: string) =>
  text.replace(/\/\*[\s\S]*?\*\//g, "").replace(/(^|[^:"'`])\/\/.*$/gm, "$1");

const PLAN_4 = {
  enableXfa: false,
  disableAutoFetch: true,
  disableStream: true,
  useSystemFonts: true,
  useWasm: false,
  iccUrl: null,
};

const NO_URLS = ["url", "cMapUrl", "standardFontDataUrl"];

class FakeWorker {
  onmessage: unknown = null;
  onerror: unknown = null;
  postMessage() {}
  terminate() {}
  addEventListener() {}
  removeEventListener() {}
}

const mocked: string[] = [];

afterEach(() => {
  vi.unstubAllGlobals();
  for (const spec of mocked.splice(0)) vi.doUnmock(spec);
  vi.resetModules();
});

type Options = Record<string, unknown>;

function expectSafe(options: Options) {
  expect(options).toMatchObject({ ...PLAN_4, useWorkerFetch: false, cMapPacked: true });
  expect(typeof options.BinaryDataFactory).toBe("function");
  for (const key of NO_URLS) expect(options[key], key).toBeUndefined();
  const wasmUrl = options.wasmUrl;
  expect(typeof wasmUrl).toBe("string");
  const resolved = new URL(wasmUrl as string, window.location.href);
  expect(resolved.origin).toBe(window.location.origin);
  expect(resolved.pathname).toMatch(/assets\/pdf-decoders\/$/);
}

test("pdf_options_fetch_nothing", async () => {
  const text = withoutComments(source("viewer/pdf/library.ts"));
  expect(text).not.toMatch(/CMapReaderFactory/);

  const { PDF_OPTIONS } = await import("../../src/viewer/pdf/library");
  expectSafe(PDF_OPTIONS as unknown as Options);
  for (const key of ["data", ...NO_URLS]) expect(Object.keys(PDF_OPTIONS)).not.toContain(key);

  const specs = [
    ...new Set([...text.matchAll(/import\(\s*["'](pdfjs-dist[^"'?]*)["']\s*\)/g)].map((m) => m[1])),
  ];
  expect(specs.length).toBeGreaterThan(0);
  const seen: Options[] = [];
  const getDocument = vi.fn((options: Options) => {
    seen.push(options);
    const promise = Promise.reject(new Error("fake load failure"));
    promise.catch(() => {});
    return { promise, destroy: vi.fn(async () => {}), onPassword: null, onProgress: null };
  });
  vi.resetModules();
  for (const spec of specs) {
    mocked.push(spec);
    vi.doMock(spec, async (importOriginal) => {
      const actual = (await importOriginal()) as Options;
      return "getDocument" in actual ? { ...actual, getDocument } : actual;
    });
  }
  vi.stubGlobal("Worker", FakeWorker);
  const fresh = await import("../../src/viewer/pdf/library");
  const bytes = new Uint8Array([0x25, 0x50, 0x44, 0x46, 0x2d]).buffer;
  await fresh.openPdf(bytes).catch(() => {});

  expect(getDocument).toHaveBeenCalled();
  for (const options of seen) {
    expect(options).toHaveProperty("data");
    expectSafe(options);
    expect(options.BinaryDataFactory).toBe(
      (fresh.PDF_OPTIONS as unknown as Options).BinaryDataFactory,
    );
  }
});
