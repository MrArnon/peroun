---
id: P4-T29
title: "Slide layout in the core"
plan: plan-4b-viewers-follow-up
status: done
depends_on: [P4-T21]
test_commit: 4bd17e95973676752c4ef9f5505a952c66c26445
feat_commit: 0e4db022a85fee6df0e280366e2b06600a019bfd
---

# P4-T29: Slide layout in the core

Lane D. Plan: `docs/plans/plan-4b-viewers-follow-up.md`; spec Section 7. A bounded layout model of
a deck (positions, sizes, fills, lines, text styles, pictures, tables, groups, backgrounds) read
through Plan 4's ZIP and XML readers, and the pictures it names.

## Files

- Modify: `crates/peroun-docs/src/layout.rs`, `app/src-tauri/src/viewer/docs.rs` (the two new
  functions)
- Tests: new `crates/peroun-docs/tests/layout.rs` (decks from `fixtures/viewers-4b/slides/`, P4-S2
  E6, and decks the tests build with Plan 4's ZIP writer helper), `app/src-tauri/tests/viewer_layout.rs`.
  The test author deletes `crates/peroun-docs/tests/stubs_d.rs` in the `test(P4-T29)` commit
- Changelog: `changelog.d/viewers-slide-layout.added.md` ("Slide decks show their slides drawn with
  their layout on every system.")

## Behaviour

- **Parts.** `ppt/presentation.xml` (`sldSz`, the slide list in order, hidden flags from each
  slide), each slide, its layout and the layout's master (by their relationships), the theme of the
  master (`a:clrScheme`, `a:fontScheme`), each slide's notes as Plan 4 reads them. Every part goes
  through Plan 4's readers (no DTD, no entity expansion, each part at most `MAX_PART_BYTES`, all at
  most `MAX_DECK_BYTES`).
- **Shapes.** `p:sp`, `p:pic`, `p:graphicFrame` (tables; charts and other graphics become
  `missing` with "Chart not shown" or "Graphic not shown"), `p:grpSp` (its `chOff` and `chExt`
  mapping children into its `off` and `ext`, so every child leaves the core in slide EMUs),
  `p:cxnSp` (a `line` box). The master's and the layout's non-placeholder shapes come first unless
  `showMasterSp="0"`. `a:xfrm`'s `off`, `ext`,
  `rot`, `flipH`, `flipV`. `prstGeom` `rect`, `roundRect`, `ellipse`, `line` and `straightConnector1`
  keep their geometry; any other preset or a custom geometry is `other` (drawn as its bounding box).
- **Placeholders.** A slide placeholder takes the layout's by `idx` when it has one, else by
  `type`; a layout placeholder takes the master's by `type` (`body`, `obj` and no type are `body`;
  `title` and `ctrTitle` are `title`; `dt`, `ftr`, `sldNum` by type). A missing `xfrm`, fill or
  `bodyPr` value takes the first one found up that chain; text styles come from the shape's
  `lstStyle`, the layout's and master's placeholder `lstStyle`, the master's `titleStyle`,
  `bodyStyle` or `otherStyle` by type, then `presentation.xml`'s `defaultTextStyle`, per level,
  nearest first (P4-S2 E6's source table is the rule set).
- **Colours.** `srgbClr`, `schemeClr` (through the master's `clrMap` and the theme), `sysClr`
  (its `lastClr`), `prstClr` (through the format's named colour table); modifiers `lumMod`, `lumOff`,
  `tint` and `shade` applied in that order of appearance, in HSL as the format describes; `alpha`
  ignored. Every colour leaves the core as `#rrggbb` lower case, checked by a pattern before it is
  sent. `gradFill` takes its first stop; `pattFill` its foreground; `noFill` is `null`.
- **Text.** `bodyPr` insets (defaults 91,440 and 45,720 EMU), `anchor`, `normAutofit`'s
  `fontScale` (default 1); paragraphs with `algn`, `lvl`, `indent` (the paragraph's left margin,
  `marL`), bullets (`buChar`, or
  `buAutoNum` as `1.`, `a.` and so on by its scheme and the paragraph's place, `buNone`); runs with
  `sz` (hundredths of a point, sent as `size` in points), `b`, `i`, `u` (any underline is `true`),
  the fill colour, `latin` typeface (`+mj-lt` and `+mn-lt` resolved to the theme's major and minor
  Latin fonts); `a:br` as a line break; fields as their text. A text body whose paragraphs hold no
  run is `text: null`. Text is plain strings; nothing is interpreted as markup.
- **Tables.** `a:tbl` grid column widths, row heights, cells' text bodies and fills; one cell per
  grid column: a merge's first cell holds `span` (`gridSpan`) and `rowSpan` (`rowSpan`), a covered
  cell (`hMerge`, `vMerge`) `span: 0`, `rowSpan: 0` and no text (P4-S2 E6).
- **Pictures.** `p:pic` `blipFill`'s `r:embed` resolved through the slide's relationships to a part
  name (`/ppt/media/image3.png`), its `srcRect` as fractions; `mc:AlternateContent` takes
  `mc:Fallback`. Backgrounds: `p:bg` `bgPr` with a solid fill or a picture, else the layout's,
  else the master's, else `null`; `p:bgRef` (`idx` 1001 and up) takes the theme's
  `bgFillStyleLst` entry, its `phClr` the reference's colour.
- **Bounds.** `MAX_SLIDES`, `MAX_SHAPES_SLIDE`, `MAX_SHAPES_DECK`, `MAX_GROUP_DEPTH`, `MAX_RUNS`,
  `MAX_LAYOUT_TEXT`: past one the rest of that slide (or deck) is left out and `truncated` is true.
- **Media.** `read_media(file, part, deck)` answers a part's bytes only when `deck` names it (a
  picture or a background), at most `MAX_MEDIA_BYTES`, and only when its bytes are PNG, JPEG, GIF,
  BMP or WebP by their magic (Plan 4's image kinds); else `DeckError::Unreadable` with "Picture
  not shown".
- **Host.** `slides_layout_with` reads the granted id's file from an opened handle as Plan 4's
  `slides_read` does (kind `pptx`, the kind-changed check) and keeps the deck's media names for the
  id; `slides_media_with` answers raw bytes through the same check.

## Interfaces

Copied verbatim from P4-T21:

```rust
pub fn read_layout(file: File) -> Result<LayoutDeck, DeckError>;
pub fn read_media(file: File, part: &str, deck: &LayoutDeck) -> Result<Vec<u8>, DeckError>;
pub fn slides_layout_with(state: &ViewerState, id: &str) -> Result<LayoutDeck, String>;
pub fn slides_media_with(state: &ViewerState, id: &str, part: &str) -> Result<Vec<u8>, String>;
```

`LayoutDeck { width, height, slides: Vec<LayoutSlide>, truncated }`, `LayoutSlide`, `Shape` (an
enum `Box`, `Picture`, `Table`, `Group`, `Missing` with the common `Frame { x, y, w, h, rotation,
flip_h, flip_v }`), `TextBody`, `Paragraph`, `Run`, `Line` and `Background` mirror the spec's
`SlideLayoutDeck` types field for field (P4-T21 wrote them in `layout.rs` with `serde`); EMU as
`i64`, rotation in degrees as `f64` (`rot` 5,400,000 is 90), text size in points as `f64`,
colours as `String`, a table cell's `span` and `row_span` as `u32`. The limits are in
`crates/peroun-docs/src/limits.rs`.

## Tests

- `deck_size_and_slide_order`: `sldSz`, the order of `sldIdLst`, hidden slides.
- `layouts_match_the_fixtures`: each deck in `fixtures/viewers-4b/slides/` answers its
  `<deck>.layout.json`, as JSON values.
- `shapes_keep_position_size_and_rotation`, `groups_nest_within_depth` (a group nine deep keeps
  eight and sets `truncated`; a child's frame mapped through `chOff`/`chExt`).
- `placeholders_inherit_from_layout_and_master`: a title placeholder without `xfrm` takes the
  layout's frame; a body placeholder's level-2 size from the master's `bodyStyle`.
- `theme_colours_and_modifiers`: `accent1` with `lumMod 75000` gives the fixture's recorded value;
  `tx1` through `clrMap`; `sysClr`'s `lastClr`.
- `colours_are_checked`: every colour in every fixture's model matches `^#[0-9a-f]{6}$`.
- `text_runs_and_paragraph_styles`, `autofit_scale`, `tables_with_spans`,
  `merged_cells_fill_every_grid_column` (sigma's merge: the first cell with `span` and `rowSpan`,
  each covered cell `span: 0`, `rowSpan: 0` and no text), `pictures_name_their_parts` (a crop as
  fractions), `alternate_content_takes_the_fallback`,
  `unsupported_shapes_are_labelled` (a chart, a custom geometry as `other`).
- `layout_bounds_hold_at_n_and_n_plus_one`: shapes a slide and a deck, runs, text bytes, with decks
  the tests build at N and N + 1.
- `dtds_are_refused`: a slide part with a DTD answers the fixed error.
- `layout_answers_for_a_granted_deck` (host), `media_only_for_named_parts` (a part on disk the
  model does not name is refused), `media_type_from_bytes` (a `.png` name holding EMF bytes is
  refused), `media_size_is_bounded`.

## Steps

- [ ] Test author (blind): the tests above, deleting `crates/peroun-docs/tests/stubs_d.rs`, in the
  `test(P4-T29)` commit.
- [ ] Implementer: green without editing tests; `cargo xtask check`.
- [ ] Reviewer: spec compliance, the test diff empty, the gate.
