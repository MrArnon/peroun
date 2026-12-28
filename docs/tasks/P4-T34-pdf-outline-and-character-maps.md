---
id: P4-T34
title: "PDF outline and character maps"
plan: plan-4b-viewers-follow-up
status: done
depends_on: [P4-T21]
test_commit: 8269a9255e6f5044dacc45c03a60c260a0f93894
feat_commit: c8319dcafd2006ab08fc33b26817da31149d2098
---

# P4-T34: PDF outline and character maps

Lane H. Plan: `docs/plans/plan-4b-viewers-follow-up.md`; spec Section 9. An outline panel in the
PDF view, and the standard character maps served by the core from the app's embedded frontend
files to a map reader the PDF library gets.

## Files

- Modify: `app/ui/src/viewer/pdf/**` (not `limits.ts`): `PdfView.tsx`, `library.ts`
  (`PDF_OPTIONS` and the map reader), new `Outline.tsx`, `outline.ts`, `pdf.css`;
  `app/src-tauri/src/viewer/cmaps.rs`
- Tests: new `app/ui/tests/pdf-outline/**` (with Plan 4's mocked library), and
  `app/src-tauri/tests/viewer_cmaps.rs`
- Changelog: `changelog.d/viewers-pdf-outline.added.md` ("PDFs show their outline, and text that
  needs the standard character maps.")

## Behaviour

- **Outline.** After a document loads, `getOutline()`; when it holds items, "Outline" shows in the
  toolbar as a toggle button (`aria-expanded`). The panel is a WAI-ARIA tree (`role="tree"`,
  items `treeitem` with `aria-level` and `aria-expanded`), open to its first level; arrows move
  and fold, Enter and a click go to the item. An item's `dest` (a name through `getDestination`,
  or an array) gives its page through `getPageIndex` and, when it names a place (`XYZ` with a top),
  the scroll inside the page; an item with `url` (or `unsafeUrl`) and no `dest` is inert, its
  address in its tooltip as text. Titles are text nodes cut to `OUTLINE_TITLE_MAX` characters;
  the walk stops at `OUTLINE_MAX_ITEMS` items or `OUTLINE_MAX_DEPTH` levels with "Outline cut".
  The panel's width is kept per window (a drag handle, 160–480 px); Escape returns focus to the
  pages.
- **Maps.** `PDF_OPTIONS` gains `useWorkerFetch: false`, `cMapPacked: true` and
  `BinaryDataFactory: MapReader` (P4-S2 E4; the library has no `CMapReaderFactory` any more).
  `MapReader`'s `fetch({ kind, filename })` answers `new Uint8Array(await viewerPdfCmap(name))`
  for `kind === "cMapUrl"` and a `filename` of `<name>.bcmap`, and throws for any other kind or
  form, so the library falls back as for a missing standard font. No `cMapUrl` or
  `standardFontDataUrl` is set. Plan 4's other options stay.
- **Core.** `cmap_with(read_asset, name)`: `name` (a file stem, `UniJIS-UCS2-H`) must be in
  `CMAP_NAMES` (the built list) and match `^[A-Za-z0-9_.+-]{1,64}$`, else "Unknown character map";
  the bytes are `read_asset("assets/pdf-cmaps/<name>.bcmap")`, which the app wires to the
  framework's asset resolver over the embedded frontend. The resolver answers `index.html` for a
  missing asset, never nothing, so an answer that is empty or whose first byte is `<` answers "The
  character map could not be read", as a missing one does. `viewer_pdf_cmap` answers raw bytes.
  In a dev build the resolver reads `app/ui/dist`, so maps show there only after a frontend build
  (P4-S2 E4).

## Interfaces

Copied verbatim from P4-T21:

```ts
export const viewerPdfCmap = (name: string) => invoke<ArrayBuffer>("viewer_pdf_cmap", { name });
```

```rust
pub const CMAP_NAMES: &[&str];
pub fn cmap_with(read_asset: &dyn Fn(&str) -> Option<Vec<u8>>, name: &str)
    -> Result<Vec<u8>, String>;
```

`OUTLINE_MAX_ITEMS`, `OUTLINE_MAX_DEPTH` and `OUTLINE_TITLE_MAX` are in `viewer/pdf/limits.ts`.

## Tests

- `outline_panel_lists_items`: the toggle appears only with an outline; the tree's roles and
  levels; folding.
- `outline_moves_to_pages`: a named destination and an explicit one reach their pages (and an
  `XYZ` top).
- `outline_bounds_hold`: items, depth and title length at N and N + 1.
- `external_outline_items_are_inert`: a URL item makes no call and shows its address as text.
- `pdf_options_fetch_nothing`: the options passed to `getDocument` have `useWorkerFetch: false`,
  the map reader, `cMapPacked: true`, no `cMapUrl`, no `standardFontDataUrl`, and Plan 4's others;
  Plan 4's `pdf_library_gets_bytes_and_safe_options` still passes.
- `the_map_reader_calls_the_core`: `fetch({ kind: "cMapUrl", filename: "UniJIS-UCS2-H.bcmap" })`
  asks `viewerPdfCmap("UniJIS-UCS2-H")` and answers its bytes as a `Uint8Array`; another `kind`,
  or a `filename` without `.bcmap`, throws without a call. P4-S2 E4's `omicron-cmap.pdf` shows its
  text with the reader and none without it.
- `cmap_names_are_listed`, `cmap_bytes_come_from_the_assets` (a fake `read_asset`),
  `unknown_names_are_refused` (`../x`, an empty name, 65 characters, a name not on the list),
  `the_fallback_page_is_not_a_map` (a fake `read_asset` answering `<!doctype html>` or nothing
  gives "The character map could not be read").

## Steps

- [ ] Test author (blind): the tests above, in the `test(P4-T34)` commit.
- [ ] Implementer: green without editing tests; `cargo xtask check` (the chunk budget).
- [ ] Reviewer: spec compliance, the test diff empty, the gate.
