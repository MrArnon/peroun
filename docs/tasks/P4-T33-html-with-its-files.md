---
id: P4-T33
title: "HTML with its files"
plan: plan-4b-viewers-follow-up
status: done
depends_on: [P4-T21]
test_commit: 74f2d1f60ab241e5759e2603ea1a3746a809ce9d
feat_commit: bb2068cf663d752b5441ca16baf2ab0e94143ba6
---

# P4-T33: HTML with its files

Lane G. Plan: `docs/plans/plan-4b-viewers-follow-up.md`; spec Section 6. `HtmlView` parses the file
inertly, reads the relative stylesheets, images and fonts inside its root through the existing
viewer commands, inlines them, and hands the frame the result. Tested against mocks of
`viewer_open_relative`, `viewer_bytes`, `viewer_text` and `viewer_close`, with the pages of
`fixtures/viewers-4b/html/` (P4-S2 E5).

## Files

- Modify: `app/ui/src/viewer/html/**` (not `limits.ts`): `HtmlView.tsx`, new `inline.ts`
  (collect, read, rewrite), `cssUrls.ts` (the `url()` and `@import` tokenizer), `html.css`
- Tests: new `app/ui/tests/html-files/**`
- Changelog: `changelog.d/viewers-html-files.added.md` ("HTML files show with the stylesheets,
  images and fonts beside them.")

## Behaviour

- **Parse.** `new DOMParser().parseFromString(text, "text/html")`; remove every `<base>`; collect,
  in document order: `link[rel~=stylesheet][href]`, `style` elements, elements with a `style`
  attribute, `img[src]`, `img[srcset]` and `picture source[srcset]` (the first candidate's URL),
  `input[type=image][src]`, `video[poster]`, SVG `image[href]` and `image[xlink:href]`. Each
  reference is read with `getAttribute`, never the resolved property (a `<base>` changes every
  resolved one, P4-S2 E5).
- **Which references.** A reference is loaded when, after trimming, it has no scheme (no
  `^[a-zA-Z][a-zA-Z0-9+.-]*:`), does not start with `//`, and is not empty or only a fragment;
  its query and fragment are dropped; it is percent-decoded once. Everything else, a `data:` URL
  included, is left as written, never rewritten (the frame's CSP is the bound: it blocked all 30
  forms P4-S2 E5 tried). `script`, `iframe`, `frame`, `object`, `embed`, `audio`, `video`
  sources and `track` are never read.
- **Reading.** Each reference resolves against the HTML file's folder (inside a stylesheet,
  against the stylesheet's) as a path joined with `/` and passed to
  `viewerOpenRelative(rootId, rel)`, where `rootId` is the HTML file's id and `rel` is relative to
  the HTML file's folder (`..` allowed; the core refuses anything outside the root). Stylesheets
  read with `viewerText` (at most `HTML_CSS_MAX`); images with `viewerBytes` only when the answered
  kind is `image` (SVG included, as `data:image/svg+xml`); fonts with `viewerBytes` by their
  extension (`font/woff2`, `font/woff`, `font/ttf`, `font/otf`). Each probe's id is closed after its
  read. `HTML_READS_AT_ONCE` (4) reads at a time; at most `HTML_FILES_MAX` files, `HTML_FILE_MAX`
  each and
  `HTML_FILES_TOTAL` in all; past a cap the rest are skipped as "too large".
- **CSS references.** `cssUrls.ts` tokenizes CSS as CSS Syntax 3 does: escapes are decoded in
  function names, `url()` tokens and strings (`\75 rl(`, `u\rl(` and a quoted hex escape load in
  the browser, so they are references). It finds `url()`, the strings of `image-set()` and
  `-webkit-image-set()`, `@import` with a string or a `url()`, and `@font-face` `src`; any other
  form is left as written.
- **Rewriting.** A stylesheet link becomes a `<style>` with the sheet's text, its own `url()`
  references rewritten and its `@import`s replaced by the imported text up to
  `HTML_IMPORT_DEPTH` levels (a cycle stops at the repeat); every `</style` in inlined CSS text,
  any case, is written `<\/style` so a stylesheet cannot end its element and add markup to the
  `srcdoc`; `url()` in `style` elements and
  attributes rewritten the same way; image and font references become `data:` URLs (base64). The
  document is serialized (`documentElement.outerHTML` with the doctype) and passed through Plan 4's
  `withCsp`, which puts the CSP meta first; a result over `HTML_SRCDOC_MAX` falls back to
  the page without its files and says "Too large to show with its files".
- **The frame.** Unchanged from Plan 4: `sandbox=""`, `referrerpolicy="no-referrer"`, the CSP meta.
  While files load, the frame shows the page without them once, then the inlined page once.
- **Switch and counts.** "Without its files" and "With its files" in the header, kept per window;
  "12 files loaded"; "3 files not loaded (outside the folder)", "(too large)" or "(not found)",
  with the names in the tooltip, as text.
- **Reload.** The HTML file's stamp (Plan 4's poll) or Reload reads every file again.

## Interfaces

Plan 4's wrappers, unchanged: `viewerOpenRelative(id, rel)`, `viewerText(id)` and
`viewerBytes(id)` (`viewer/viewerApi.ts`), `viewerClose(id)` (`api.ts`); Plan 4's
`withCsp(html: string): string` and `FRAME_CSP` from `viewer/frame/srcdoc.ts`.
`HTML_FILES_MAX`, `HTML_FILE_MAX`, `HTML_FILES_TOTAL`, `HTML_CSS_MAX`, `HTML_READS_AT_ONCE`,
`HTML_IMPORT_DEPTH` and `HTML_SRCDOC_MAX` are in `viewer/html/limits.ts`.

## Tests

- `stylesheets_are_inlined` (a sheet holding `</STYLE><img src=x>` stays one `style` element with
  that text escaped, and the serialized page holds no `img` from it),
  `imports_follow_three_levels` (a fourth is left out; a cycle stops),
  `css_urls_become_data_urls` (quoted, unquoted and escaped forms from P4-S2 E5's `escapes.html`,
  `image-set()` and `-webkit-image-set()` strings, `@import url()`),
  `images_srcset_and_posters`, `fonts_load_through_font_face`.
- `only_files_inside_the_root_load`: a refused `viewerOpenRelative` is counted "outside the folder".
- `remote_and_script_references_stay_out`: `https:`, `//host`, `data:`, `javascript:`, `file:`
  and script, frame and media sources make no wrapper call.
- `base_elements_are_removed`; `references_are_read_as_written`: with a `<base>` in the page, each
  collected reference is the attribute's text, and a `data:` URL in an attribute or in CSS is left
  byte for byte.
- `html_limits_hold`: each cap at N and N + 1.
- `frame_attributes_are_unchanged`: Plan 4's frame test against the inlined page.
- `without_its_files_switch`, `loaded_and_skipped_counts`, `probe_ids_are_closed`,
  `reload_reads_every_file`.

## Steps

- [ ] Test author (blind): the tests above, in the `test(P4-T33)` commit.
- [ ] Implementer: green without editing tests; `cargo xtask check` (the chunk budget).
- [ ] Reviewer: spec compliance, the test diff empty, the gate.
