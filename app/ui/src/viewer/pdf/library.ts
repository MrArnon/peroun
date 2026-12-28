import type { PDFDocumentLoadingTask, PDFPageProxy } from "pdfjs-dist";
import workerSrc from "pdfjs-dist/build/pdf.worker.min.mjs?url";
import { viewerPdfCmap } from "../viewerApi";
import type { RawOutline } from "./outline.ts";

export type PdfPage = {
  width: number;
  height: number;
  render(canvas: HTMLCanvasElement, scale: number): { promise: Promise<void>; cancel(): void };
  text(): Promise<string>;
  textLayer(container: HTMLElement, scale: number): Promise<void>;
  // Where a point in page units shows below the page's top at scale 1, rotation and box applied.
  yOf?(x: number, y: number): number;
};

// The outline members carry the library's names; a document without them has no outline.
export type PdfDoc = {
  pages: number;
  page(n: number): Promise<PdfPage>;
  destroy(): void;
  getOutline?(): Promise<RawOutline[] | null>;
  getDestination?(name: string): Promise<unknown[] | null>;
  getPageIndex?(ref: object): Promise<number>;
};

export class PdfPasswordError extends Error {}

const MAP_FILE = /^([A-Za-z0-9_.+-]{1,64})\.bcmap$/;

// The library asks this for its binary files; only the character maps are answered, by the core.
class MapReader {
  async fetch({ kind, filename }: { kind: string; filename: string }): Promise<Uint8Array> {
    const name = kind === "cMapUrl" ? MAP_FILE.exec(filename)?.[1] : undefined;
    if (!name) throw new Error(`Not an app file: ${kind} ${filename}`);
    return new Uint8Array(await viewerPdfCmap(name));
  }
}

// The decoders are app files; the worker loads them by name from this folder, only when needed.
export const PDF_OPTIONS: Readonly<Record<string, unknown>> = Object.freeze({
  enableXfa: false,
  disableAutoFetch: true,
  disableStream: true,
  useSystemFonts: true,
  useWasm: false,
  wasmUrl: new URL(`${import.meta.env.BASE_URL}assets/pdf-decoders/`, window.location.href).href,
  iccUrl: null,
  useWorkerFetch: false,
  cMapPacked: true,
  BinaryDataFactory: MapReader,
});

type Lib = typeof import("pdfjs-dist");

let loading: Promise<Lib> | null = null;

function library(): Promise<Lib> {
  loading ??= import("pdfjs-dist").then((lib) => {
    lib.GlobalWorkerOptions.workerSrc = workerSrc;
    return lib;
  });
  return loading;
}

function wrapPage(lib: Lib, page: PDFPageProxy): PdfPage {
  const base = page.getViewport({ scale: 1 });
  return {
    width: base.width,
    height: base.height,
    render(canvas, scale) {
      const viewport = page.getViewport({ scale });
      canvas.width = Math.floor(viewport.width);
      canvas.height = Math.floor(viewport.height);
      const task = page.render({
        canvas,
        viewport,
        annotationMode: lib.AnnotationMode.DISABLE,
      });
      return { promise: task.promise.then(() => undefined), cancel: () => task.cancel() };
    },
    async text() {
      const content = await page.getTextContent();
      return content.items
        .map((item) => ("str" in item ? item.str + (item.hasEOL ? "\n" : "") : ""))
        .join("");
    },
    async textLayer(container, scale) {
      container.replaceChildren();
      container.style.setProperty("--total-scale-factor", String(scale));
      container.style.setProperty("--scale-round-x", "1px");
      container.style.setProperty("--scale-round-y", "1px");
      const layer = new lib.TextLayer({
        textContentSource: page.streamTextContent(),
        container,
        viewport: page.getViewport({ scale }),
      });
      await layer.render();
    },
    yOf: (x, y) => base.convertToViewportPoint(x, y)[1],
  };
}

export async function openPdf(bytes: ArrayBuffer): Promise<PdfDoc> {
  const lib = await library();
  const data = new Uint8Array(bytes);
  const task: PDFDocumentLoadingTask = lib.getDocument({ data, ...PDF_OPTIONS });
  let doc: Awaited<PDFDocumentLoadingTask["promise"]>;
  try {
    doc = await task.promise;
  } catch (e) {
    void task.destroy();
    if (e instanceof lib.PasswordException) throw new PdfPasswordError(e.message);
    throw e;
  }
  const pages = new Map<number, Promise<PdfPage>>();
  return {
    pages: doc.numPages,
    page(n) {
      let found = pages.get(n);
      if (!found) {
        found = doc.getPage(n).then((p) => wrapPage(lib, p));
        pages.set(n, found);
      }
      return found;
    },
    destroy() {
      void task.destroy();
    },
    getOutline: () => doc.getOutline() as Promise<RawOutline[] | null>,
    getDestination: (name) => doc.getDestination(name),
    getPageIndex: (ref) => doc.getPageIndex(ref as Parameters<typeof doc.getPageIndex>[0]),
  };
}
