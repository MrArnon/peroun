// @ts-expect-error the UI's types leave out Node.js
import { existsSync, readFileSync } from "node:fs";
// @ts-expect-error the UI's types leave out Node.js
import { fileURLToPath } from "node:url";
import { beforeEach, expect, test, vi } from "vitest";
import { PDF_OPTIONS } from "../../src/viewer/pdf/library";
import * as viewerApi from "../../src/viewer/viewerApi";

vi.mock("../../src/viewer/viewerApi");

const HERE: string = import.meta.url;
const REPO = new URL(HERE.replace(/app\/ui\/tests\/pdf-outline\/[^/]+$/, ""));
const PDFJS = [
  HERE.replace(/tests\/pdf-outline\/[^/]+$/, "node_modules/pdfjs-dist/"),
  HERE.replace(/app\/ui\/tests\/pdf-outline\/[^/]+$/, "node_modules/pdfjs-dist/"),
]
  .map((href) => new URL(href))
  .find((dir) => existsSync(fileURLToPath(dir)));

const readBytes = (url: URL): Uint8Array => new Uint8Array(readFileSync(fileURLToPath(url)));

type Reader = { fetch(request: { kind: string; filename: string }): Promise<Uint8Array> };
type ReaderClass = new (options: {
  cMapUrl: string | null;
  standardFontDataUrl: string | null;
  wasmUrl: string | null;
}) => Reader;

const options = PDF_OPTIONS as unknown as Record<string, unknown>;

function reader(): Reader {
  const Factory = options.BinaryDataFactory as ReaderClass;
  expect(typeof Factory).toBe("function");
  return new Factory({
    cMapUrl: null,
    standardFontDataUrl: null,
    wasmUrl: (options.wasmUrl as string | undefined) ?? null,
  });
}

const attempt = (r: Reader, kind: string, filename: string) =>
  Promise.resolve().then(() => r.fetch({ kind, filename }));

beforeEach(() => {
  vi.mocked(viewerApi.viewerPdfCmap).mockReset();
});

async function pageText(withReader: boolean): Promise<string> {
  const pdfjs = await import("pdfjs-dist/legacy/build/pdf.mjs");
  const base: Record<string, unknown> = { ...options };
  if (!withReader) delete base.BinaryDataFactory;
  const data = readBytes(new URL("fixtures/viewers-4b/pdf/omicron-cmap.pdf", REPO));
  const task = pdfjs.getDocument({ ...base, data, verbosity: 0 });
  try {
    const doc = await task.promise;
    const page = await doc.getPage(1);
    const content = await page.getTextContent();
    return content.items.map((i) => ("str" in i ? i.str : "")).join(" ");
  } finally {
    await task.destroy();
  }
}

test("the_map_reader_calls_the_core", { timeout: 60_000 }, async () => {
  const fake = new Uint8Array([0x02, 0xfa, 0xce]);
  vi.mocked(viewerApi.viewerPdfCmap).mockResolvedValue(fake.slice().buffer as ArrayBuffer);
  const r = reader();
  const answer = await r.fetch({ kind: "cMapUrl", filename: "UniJIS-UCS2-H.bcmap" });
  expect(viewerApi.viewerPdfCmap).toHaveBeenCalledTimes(1);
  expect(viewerApi.viewerPdfCmap).toHaveBeenCalledWith("UniJIS-UCS2-H");
  expect(answer).toBeInstanceOf(Uint8Array);
  expect([...answer]).toEqual([...fake]);

  vi.mocked(viewerApi.viewerPdfCmap).mockClear();
  for (const [kind, filename] of [
    ["standardFontDataUrl", "FoxitSymbol.pfb"],
    ["wasmUrl", "openjpeg.wasm"],
    ["iccUrl", "fake-profile.icc"],
    ["cMapUrl", "UniJIS-UCS2-H"],
    ["cMapUrl", "UniJIS-UCS2-H.txt"],
  ]) {
    await expect(attempt(r, kind, filename), `${kind} ${filename}`).rejects.toBeDefined();
  }
  expect(viewerApi.viewerPdfCmap).not.toHaveBeenCalled();

  expect(PDFJS, "pdfjs-dist is installed").toBeDefined();
  vi.mocked(viewerApi.viewerPdfCmap).mockImplementation(async (name: string) => {
    const bytes = readBytes(new URL(`cmaps/${name}.bcmap`, PDFJS));
    return bytes.buffer.slice(bytes.byteOffset, bytes.byteOffset + bytes.byteLength) as ArrayBuffer;
  });
  const shown = await pageText(true);
  expect(shown).toContain("Synthetic line in Latin script.");
  expect(shown).toContain("フェイク");
  expect(shown).toContain("テキスト");
  expect(viewerApi.viewerPdfCmap).toHaveBeenCalledWith("UniJIS-UCS2-H");

  vi.mocked(viewerApi.viewerPdfCmap).mockClear();
  const plain = await pageText(false);
  expect(plain).toContain("Synthetic line in Latin script.");
  expect(plain).not.toContain("フェイク");
  expect(plain).not.toContain("テキスト");
  expect(viewerApi.viewerPdfCmap).not.toHaveBeenCalled();
});
