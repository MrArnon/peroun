---
id: P4-T15
title: "Images and PDF"
plan: plan-4-viewers
status: todo
depends_on: [P4-T02]
test_commit: null
feat_commit: null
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
  `{ "kb": 8 }`) and the two budget files for the library chunk and its worker under the names
  P4-S1 recorded (`{ "kb": 145 }`, `{ "kb": 385 }`)
- Tests: `app/ui/tests/media-viewer/**`, with `../../src/api` mocked, `URL.createObjectURL`
  stubbed, and `pdf/library.ts` mocked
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
  `openPdf(bytes)` calling `getDocument({ data, isEvalSupported: false, enableXfa: false,
  disableAutoFetch: true, disableStream: true, useSystemFonts: true })`, never with a `url`,
  `cMapUrl` or `standardFontDataUrl`.
- Pages: a virtual column of page boxes sized from each page's viewport at the current scale;
  a page renders to a canvas when it comes within one screen of view and releases its canvas when
  it is three screens away; a text layer over it allows selection. No annotation layer, no forms,
  no links.
- Toolbar: "Page 3 of 20" with a number field (Enter jumps), Previous and Next page, "Fit width"
  (the default), "100%", "Zoom in", "Zoom out"; zoom keeps the current page in view.
- Find (⌘F, Ctrl+F): page texts come from `getTextContent` as needed; Enter goes to the next page
  holding the text (case-insensitive) and marks its matches in the text layer; "No more matches".
- A password-protected PDF → "This PDF is protected by a password" with "Open in default app";
  another failure → "This PDF could not be shown".
- Unmount and reload destroy the document (`destroy()`), cancelling renders.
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
- `pdf_library_gets_bytes_and_safe_options`: `library.ts`'s source passes `data` and the options
  above to `getDocument` and names no `url`, `cMapUrl`, `standardFontDataUrl` or annotation layer;
  `PDF_OPTIONS.isEvalSupported` is `false`.
- `pages_render_when_visible`: with a 20-page mocked document, only the pages within a screen
  render; scrolling renders the next and releases far ones.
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
