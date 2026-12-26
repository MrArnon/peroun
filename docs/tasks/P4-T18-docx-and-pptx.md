---
id: P4-T18
title: "DOCX and PPTX"
plan: plan-4-viewers
status: done
depends_on: [P4-T17]
test_commit: 6e180d9158aea1afc7ad6b7745a5abe692d89bf0
feat_commit: e12bb4fadef7c65901b89f048383f7f9dfd14e95
---

# P4-T18: DOCX and PPTX

Lane J, third. The lazy `DocxView` lays a DOCX out as pages with `docx-preview` inside a shadow
root, so the document's styles stay inside it and its links do nothing; the lazy `PptxView` shows
the core's slide outline.

## Files

- Modify: `app/ui/src/viewer/office/{DocxView,PptxView}.tsx` (the placeholders)
- Create: `app/ui/src/viewer/office/{docxLibrary.ts,inertLinks.ts,SlideCard.tsx,office.css}`,
  `app/ui/lazy-chunks.d/{DocxView,PptxView}.json` (`{ "kb": 4 }` each) and the budget file for the
  library chunk, `docxLibrary.json` (`{ "kb": 56 }`, the group P4-T02 names; P4-S1 confirms)
- Tests: `app/ui/tests/office-viewer/**`, with `../../src/viewer/viewerApi` (`viewerBytes`,
  `slidesRead`), `../../src/api` (`viewerOpenDefault`, behind "Open in default app") and
  `office/docxLibrary.ts` mocked; `app/ui/tests/office-viewer-library/alt-chunks.test.ts` runs
  the real `docxLibrary.ts` without that mock
- Changelog: `changelog.d/office-viewers.added.md` ("DOCX files show as pages and PPTX files as a
  slide outline.")

## Behaviour

### DOCX

- `docxLibrary.ts` is the only module that imports `docx-preview`, dynamically; it exposes
  `renderDocx(bytes, body, styles)` calling `renderAsync(blob, body, styles, DOCX_OPTIONS)` with
  `DOCX_OPTIONS = { className: "docx", inWrapper: true, ignoreWidth: false, ignoreHeight: false,
  ignoreFonts: true, breakPages: true, ignoreLastRenderedPageBreak: true, experimental: false,
  trimXmlDeclaration: true, useBase64URL: true, renderHeaders: true, renderFooters: true,
  renderFootnotes: true, renderEndnotes: true, renderComments: false, renderChanges: false,
  renderAltChunks: false, debug: false }`. `renderAltChunks: false` matters most: the library
  otherwise renders a document's embedded HTML part as an unsandboxed `iframe srcdoc` in the
  app's origin, outside the shadow root. `useBase64URL: true` gives images `data:` URLs, which the
  library would otherwise leave as `blob:` URLs it never revokes.
- `DocxView`: `viewerBytes(file.id)` on mount and on each `reloadKey`; a host element attaches an
  open shadow root holding a `<style>` container and a body container, cleared before each render;
  `renderDocx` renders into them.
- **Links.** After rendering, `makeLinksInert(root)` removes every `href` (keeping it as `title`),
  sets `role="link"` and `aria-disabled="true"` and `tabindex="-1"`; a capture-phase `click` and
  `auxclick` listener on the shadow root prevents the default and stops propagation for any
  element inside an anchor.
- **Zoom.** "Fit width" (the default: the page width scaled to the view, at most 100%) and
  "100%", by a CSS scale on the wrapper.
- Pages are white with a shadow on the view's background, in both themes.
- A failure → "This document could not be shown" with "Open in default app".
- A reload keeps the scroll offset of the pages (as a fraction when the height changed); the
  slide outline keeps its scroll offset and which notes are open.

### PPTX

- `slidesRead(file.id)` on mount and on each `reloadKey`; a refusal shows its message.
- The thumbnail, when present, above the first card as an `img` with a `data:` URL and the alt
  text "Deck thumbnail".
- One card per slide (an article labelled "Slide 3"): the number, "Hidden" when hidden, the title
  as a heading (or "Untitled slide"), then its blocks in order: text paragraphs as nested lists by
  `level` (bullet paragraphs as list items, others as plain lines), tables as small grids
  (`role="table"`), pictures as "Picture: <name>" (or "Picture"). Notes fold under a "Notes"
  disclosure, closed by default.
- `truncated` → "Parts of this deck are too large to show here".
- All text renders as text nodes.

## Interfaces

```ts
// office/docxLibrary.ts
export const DOCX_OPTIONS: Readonly<Record<string, unknown>>;
export function renderDocx(bytes: ArrayBuffer, body: HTMLElement, styles: HTMLElement)
  : Promise<void>;
// office/inertLinks.ts
export function makeLinksInert(root: ShadowRoot | HTMLElement): void;
export function blockLinkClicks(root: ShadowRoot): () => void;   // returns the remover
// office/SlideCard.tsx
export function SlideCard(props: { slide: Slide }): JSX.Element;
```

## Tests

UI, `app/ui/tests/office-viewer/`:

- `docx_renders_into_a_shadow_root`: the mocked `renderDocx` is called with elements whose root
  node is a `ShadowRoot` attached to the view's host.
- `docx_options_are_safe`: `DOCX_OPTIONS.renderAltChunks` is `false`, `renderChanges` `false`,
  `ignoreFonts` `true`, `useBase64URL` `true`, `experimental` `false`, `renderComments` `false`.
- `alt_chunks_never_render` (in `office-viewer-library/alt-chunks.test.ts`, no library mock):
  rendering the P4-S1 altChunk fixture with the real `renderDocx` leaves no `iframe` anywhere in the
  document or the shadow root.
- `document_styles_stay_in_the_shadow_root`: a mocked render that adds `<style>body { color: red
  }</style>` to the style container → the document's `body` computed colour is unchanged and the
  style element is inside the shadow root.
- `links_are_inert_with_their_address`: after rendering `<a href="https://x.test">x</a>`, the
  anchor has no `href`, `title` `https://x.test` and `aria-disabled`; a click is default-prevented
  and does not reach a window listener in the bubble phase.
- `docx_zoom`: "100%" and "Fit width" change the wrapper's scale.
- `docx_failure_says_so`: a rejecting `renderDocx` → the fixed line and "Open in default app".
- `docx_library_is_lazy`: no module outside `office/docxLibrary.ts` imports `docx-preview`, and it
  imports it dynamically.
- `slides_show_in_order_with_numbers`: three slides → three articles "Slide 1" to "Slide 3" with
  their titles; a slide without a title → "Untitled slide".
- `levels_and_bullets`: paragraphs at levels 0, 1, 1, 0 → nested lists in that shape; a
  non-bullet paragraph is a plain line.
- `tables_and_pictures`: a 2×3 table renders as a `role="table"` with six cells; pictures show
  "Picture: alpha chart" and "Picture".
- `notes_fold`: "Notes" is a closed disclosure; opening it shows the notes text.
- `hidden_slides_are_marked`: a hidden slide shows "Hidden".
- `thumbnail_above_the_first_slide`: an `img` with alt "Deck thumbnail" precedes the first article.
- `slide_text_is_inert`: slide text `<b>x</b>` renders as text.
- `reload_keeps_the_scroll_offset`: a DOCX scrolled to 600 px and a deck scrolled to 300 px with
  slide 2's notes open keep both after a new `reloadKey`.
- `office_views_are_lazy`: `VIEWS.docx` and `VIEWS.pptx` import their views dynamically.

## Steps

- [ ] Write the tests above in a sparse worktree; run `npm run --workspace app/ui test:run --
  tests/office-viewer`; they fail. Commit `test(P4-T18): …`.
- [ ] `docxLibrary.ts`, `inertLinks.ts`, `DocxView`; `SlideCard`, `PptxView`; the CSS and budget
  files.
- [ ] The tests pass; `cargo xtask check` passes; the views and the library chunk within budget.
- [ ] In the browser demo, the DOCX fixture renders and makes no request outside the app.
- [ ] `feat(P4-T18): …`.
