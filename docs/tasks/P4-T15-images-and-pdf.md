---
id: P4-T15
title: "Images and PDF"
plan: plan-4-viewers
status: done
depends_on: [P4-T02]
test_commit: b3660d6f87e521bb2d36d38ba84515a77d4a54b4
feat_commit: 75e38dcf9825c2a579aa9c3d312702f72fbd8b5c
---

# P4-T15: Images and PDF

Lane I. The lazy `ImageView` shows an image through a `blob:` URL with fit, actual size, zoom and
pan; the lazy `PdfView` renders PDF pages with `pdfjs-dist` behind a small interface, given bytes
and safe options only.

## Files

- Modify: `app/ui/src/viewer/image/ImageView.tsx`, `app/ui/src/viewer/pdf/PdfView.tsx`
  (placeholders)
- Create: `app/ui/src/viewer/image/{zoom.ts,image.css}`, `app/ui/src/viewer/pdf/{library.ts,
  Page.tsx,find.ts,pdf.css}`, `app/ui/lazy-chunks.d/{ImageView,PdfView}.json` (`{ "kb": 4 }`,
  `{ "kb": 8 }`), `pdfLibrary.json` (`{ "kb": 145 }`, the chunk P4-T02's group names),
  `pdf.worker.min.json` (`{ "kb": 385 }`, the worker emitted as `.mjs`), and the budget files of
  the two image decoders that P4-T02's build step copies under their exact names into
  `assets/pdf-decoders/`: `jbig2_nowasm_fallback.json` (`{ "kb": 44 }`) and
  `openjpeg_nowasm_fallback.json` (`{ "kb": 92 }`), replacing P4-T02's placeholders
- Tests: `app/ui/tests/media-viewer/**`, with `../../src/viewer/viewerApi` (`viewerBytes`) and
  `../../src/api` (`viewerOpenDefault`, behind "Open in default app") mocked,
  `URL.createObjectURL` stubbed, `IntersectionObserver` replaced by a test double that the test
  triggers per element, and `pdf/library.ts` mocked
- Changelog: `changelog.d/image-and-pdf-viewers.added.md` ("Images and PDF files show in the
  viewer, with zoom, and for PDF page jump and find.")

## Behaviour

### Images

- `viewerBytes(file.id)` on mount and on each `reloadKey` → `new Blob([bytes], { type:
  file.mediaType })` → `URL.createObjectURL`; the previous URL is revoked when replaced and on
  unmount. The image is an `<img>` with `alt` = the file name and `decoding="async"`.
- Toolbar: "Fit" (the default: the whole image in the view, never above 100%), "100%", "Zoom in",
  "Zoom out" (steps 10%, 25%, 50%, 75%, 100%, 150%, 200%, 300%, 400%, 800%); ⌘+ and ⌘− (Ctrl
  elsewhere) and the wheel with that modifier zoom around the pointer; the current zoom as a
  percentage; the natural pixel size ("1600 × 900 px").
- Panning: scrolling, and dragging with the primary button when the image is larger than the
  view (the cursor shows it can be dragged).
- A checkerboard (from existing tokens) behind the image shows transparency.
- An `error` event → "This image type cannot be shown here" with "Open in default app" (the
  header's quick preview stays).
- SVG shows only as this `<img>`; nothing inserts its markup into the page.

### PDF

- `pdf/library.ts` is the only module that imports `pdfjs-dist`, dynamically, with the worker as
  an app file URL (`pdfjs-dist/build/pdf.worker.min.mjs?url`) set once as `workerSrc`. It exposes
  `openPdf(bytes)` calling `getDocument({ data, ...PDF_OPTIONS })` with `PDF_OPTIONS = {
  enableXfa: false, disableAutoFetch: true, disableStream: true, useSystemFonts: true, useWasm:
  false, wasmUrl: <the app folder of the two decoders, ending in "/">, iccUrl: null,
  useWorkerFetch: true }` (P4-S1: the decoders then load by `import()` inside the worker, which
  `script-src 'self'` allows, and nothing else is requested), never with a `url`, `cMapUrl` or
  `standardFontDataUrl`. The library has no eval option any more; the app's CSP, which allows
  neither `'unsafe-eval'` nor `'wasm-unsafe-eval'`, is what keeps it from evaluating code in the
  window; in its worker, which the CSP does not reach, the guard is `pdf_worker_never_evaluates`.
- The JBIG2 and JPEG 2000 decoders (`jbig2_nowasm_fallback.js`, BSD-3-Clause with the library's
  Apache-2.0 glue; `openjpeg_nowasm_fallback.js`, BSD-2-Clause) ship as app files and load only
  when a PDF holds such an image, so scanned PDFs render; P4-T02 names their licences in
  `THIRD_PARTY_NOTICES.md`.
- Pages: a column of page boxes sized from each page's viewport at the current scale, each
  watched by an `IntersectionObserver` (root: the view, `rootMargin` one view height); a page
  renders to a canvas when it comes within one screen of view and releases its canvas when
  it is three screens away; a text layer over it allows selection. No annotation layer, no forms,
  no links.
- Toolbar: "Page 3 of 20" with a number field (Enter jumps), Previous and Next page, "Fit width"
  (the default), "100%", "Zoom in", "Zoom out"; zoom keeps the current page in view.
- Find (⌘F, Ctrl+F): page texts come from `getTextContent` as needed; Enter goes to the next page
  holding the text (case-insensitive) and marks its matches in the text layer; "No more matches".
- A password-protected PDF → "This PDF is protected by a password" with "Open in default app";
  another failure → "This PDF could not be shown".
- Unmount and reload destroy the document (`destroy()`), cancelling renders. A reload opens the
  new document at the page that was shown, clamped to its page count, and keeps the zoom. The
  image view keeps its zoom and scroll offset across a reload.
- In both themes pages are white with a subtle border, on the view's background.

## Interfaces

```ts
// image/zoom.ts
export const ZOOM_STEPS: readonly number[];   // 0.1 … 8
export function nextZoom(current: number, direction: 1 | -1): number;
export function fitScale(natural: { w: number; h: number }, view: { w: number; h: number })
  : number;                                    // at most 1
// pdf/library.ts
export type PdfPage = { width: number; height: number;      // at scale 1
  render(canvas: HTMLCanvasElement, scale: number): { promise: Promise<void>; cancel(): void };
  text(): Promise<string>;
  textLayer(container: HTMLElement, scale: number): Promise<void> };
export type PdfDoc = { pages: number; page(n: number): Promise<PdfPage>; destroy(): void };
export class PdfPasswordError extends Error {}
export function openPdf(bytes: ArrayBuffer): Promise<PdfDoc>;
export const PDF_OPTIONS: Readonly<Record<string, unknown>>;  // the options above, without data
```

## Tests

UI, `app/ui/tests/media-viewer/`:

- `image_shows_through_a_blob_url`: `viewerBytes` answering bytes → a `Blob` of `mediaType` →
  `<img src="blob:…" alt="alpha.png">`.
- `fit_and_actual_size`: `fitScale({ w: 1600, h: 900 }, { w: 800, h: 800 })` is 0.5, and never
  above 1; "100%" sets the scale to 1.
- `zoom_keys_and_wheel`: ⌘+ and the modified wheel step through `ZOOM_STEPS`; an unmodified
  wheel only scrolls.
- `dimensions_in_the_toolbar`: after `load` with natural 1600 × 900 → "1600 × 900 px" and the
  zoom percentage.
- `undecodable_image_says_so`: an `error` event → the fixed line and "Open in default app".
- `svg_only_as_an_image`: an SVG file → one `img` element and no `svg` element in the page.
- `blob_urls_are_revoked`: a new `reloadKey` revokes the old URL; unmount revokes the last.
- `pdf_library_gets_bytes_and_safe_options`: `library.ts`'s source passes `data` and
  `PDF_OPTIONS` to `getDocument` and names no `url`, `cMapUrl`, `standardFontDataUrl` or
  annotation layer; `PDF_OPTIONS.useWasm` is `false`, `iccUrl` `null`, and `wasmUrl` a path of the
  app ending in `/`; nothing sets `GlobalWorkerOptions.rendererSrc` (the library's rendering
  worker, an extra chunk nothing budgets).
- `pdf_worker_never_evaluates`: the installed `pdfjs-dist/build/pdf.worker.min.mjs` and the two
  decoders in `pdfjs-dist/wasm/` hold no `new Function(` and no `eval(`. The app's CSP does not
  reach the worker (Tauri sends it only with HTML; P4-S1), so this is the worker's eval guard; a
  library update that adds either fails here.
- `pdf_reload_keeps_the_page`: on page 7 of 20, a new `reloadKey` opens the new document and
  shows page 7; with 5 pages it shows page 5.
- `image_reload_keeps_zoom_and_scroll`: at 200% scrolled to (300, 120), a reload keeps both.
- `pages_render_when_visible`: with a 20-page mocked document, triggering the observer for pages
  1 and 2 renders those two only; triggering page 6 and leaving page 1 releases page 1's canvas.
- `page_jump_and_count`: "Page 1 of 20"; typing 7 and Enter scrolls to page 7; Next goes to 8.
- `pdf_zoom`: "Fit width" scales to the view's width; Zoom in grows the page boxes.
- `pdf_find_moves_to_the_page`: page texts `["a", "b", "alpha"]` → finding "ALPHA" goes to page 3;
  again → "No more matches".
- `password_pdf_says_so`: `openPdf` rejecting with `PdfPasswordError` → the fixed line.
- `pdf_is_destroyed_on_unmount`: unmount calls `destroy()` and cancels a running render.
- `pdf_library_is_lazy`: `PdfView` imports `./library` only dynamically, and no module outside
  `pdf/library.ts` imports `pdfjs-dist`.
- `image_and_pdf_views_are_lazy`: `VIEWS.image` and `VIEWS.pdf` import their views dynamically.

## Steps

- [ ] Write the tests above in a sparse worktree; run `npm run --workspace app/ui test:run --
  tests/media-viewer`; they fail. Commit `test(P4-T15): …`.
- [ ] `ImageView` with zoom and pan; `library.ts`; `PdfView` with pages, text layer, zoom and
  find; the CSS; the four budget files.
- [ ] The tests pass; `cargo xtask check` passes; the chunks within their budgets.
- [ ] In the browser demo, the fixture PDF and each fixture image render, and the network log
  shows no request outside the app.
- [ ] `feat(P4-T15): …`.
