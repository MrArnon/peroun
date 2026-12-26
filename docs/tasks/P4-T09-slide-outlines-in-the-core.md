---
id: P4-T09
title: "Slide outlines in the core"
plan: plan-4-viewers
status: done
depends_on: [P4-T08]
test_commit: dac1d5ecdda9c8ecc0bc415861e6456b6440dce3
feat_commit: 34d4a08b3999e1353e67af9978ac817b1e0cdac4
---

# P4-T09: Slide outlines in the core

Lane D, second. `peroun-docs` reads a PPTX deck into a text outline: slides in the deck's order,
their titles, text with bullet levels, tables, pictures by name, notes, hidden marks and the deck's
thumbnail, through bounded ZIP and XML reading.

## Files

- Modify: `crates/peroun-docs/src/lib.rs`, `app/src-tauri/src/viewer/docs.rs` (the slides half)
- Create: `crates/peroun-docs/src/{slides,zipread}.rs`
- Tests: `crates/peroun-docs/tests/slides.rs`, `app/src-tauri/tests/viewer_docs.rs` (its slides
  test); decks written by the tests with `zip` and minimal XML, plus `fixtures/viewers/**`
- Changelog: none (P4-T18 describes slides)

## Behaviour

- **Bounded ZIP.** `zipread` opens the archive (refusing one whose central directory holds more
  than 10,000 entries, `TooLarge`) and reads a named part only through a reader that
  stops at 8 MB unpacked per part and 64 MB per deck (`TooLarge`, "This deck is too large to show
  here"); entry names are never used as paths. A part that is missing → `Unreadable` ("This deck
  could not be read").
- **XML.** `quick-xml` with no DTD processing: a part holding `<!DOCTYPE` is refused
  (`Unreadable`); entities other than the five predefined ones and character references are not
  expanded.
- **Order.** `ppt/presentation.xml`'s `p:sldIdLst` in order, each `r:id` resolved through
  `ppt/_rels/presentation.xml.rels` to its slide part. Targets resolve against the folder of the
  part that names them, with `..` normalised inside the archive (`ppt/slides/../notesSlides/…`
  is `ppt/notesSlides/…`); a target that climbs above the archive root, an absolute one, or one
  with `TargetMode="External"` is ignored. At most 1,000 slides; more sets `truncated`.
- **A slide.** `number` from 1 in deck order; `hidden` when `p:sld` has `show="0"`. Shapes in
  `p:spTree` order, groups flattened in order: a shape with a text body becomes a `Text` block, one
  paragraph per `a:p` with `level` from `a:pPr/@lvl` (0 when absent), `bullet` `false` when
  `a:buNone` is set or the shape is a title placeholder, else `true` for body placeholders and
  `false` for plain text boxes; runs (`a:t`), fields and `a:br` (as a space) joined; empty
  paragraphs dropped. The title placeholder (`type="title"` or `"ctrTitle"`) gives `title` and no
  block. A `graphicFrame` holding `a:tbl` becomes a `Table` block of cell texts (row by row); a
  `p:pic` becomes a `Picture` with its `cNvPr/@descr`, else `@name`, else `None`.
- **Notes.** The slide's rels name its notes slide; its body placeholder's paragraphs joined with
  `\n` give `notes` (`None` when absent or empty).
- **Thumbnail.** `docProps/thumbnail.jpeg` (or `.png`) up to 2 MB, base64, with its media type;
  `None` otherwise.
- **Text.** Control characters other than `\t` and `\n` are removed from every string.
- **Command.** `slides_read(id)`: `granted(app, id)`, read at most 200 MB, `read_slides`, the DTO.

## Interfaces

```rust
pub const MAX_PART_BYTES: u64 = 8 * 1024 * 1024;
pub const MAX_DECK_BYTES: u64 = 64 * 1024 * 1024;
pub const MAX_SLIDES: usize = 1_000;
pub const MAX_ZIP_ENTRIES: usize = 10_000;
pub const MAX_THUMBNAIL_BYTES: u64 = 2 * 1024 * 1024;
pub struct Paragraph { pub level: u8, pub bullet: bool, pub text: String }
pub enum Block { Text(Vec<Paragraph>), Table(Vec<Vec<String>>), Picture(Option<String>) }
pub struct Slide { pub number: u32, pub hidden: bool, pub title: Option<String>,
    pub blocks: Vec<Block>, pub notes: Option<String> }
pub struct Deck { pub slides: Vec<Slide>, pub thumbnail: Option<Image>, pub truncated: bool }
pub enum DeckError { Unreadable, TooLarge }
impl DeckError { pub fn message(&self) -> &'static str; }
pub fn read_slides(path: &Path) -> Result<Deck, DeckError>;
// app/src-tauri/src/viewer/docs.rs
pub fn slides_read_with(path: &Path) -> Result<SlideDeck /* the DTO */, String>;
```

## Tests

Rust, `crates/peroun-docs/tests/slides.rs`, on decks written by a test helper (content types,
presentation, rels, slides, notes; synthetic text):

- `slides_in_deck_order`: slide parts named `slide3.xml`, `slide1.xml`, `slide2.xml` listed in the
  order 2, 3, 1 → numbers 1, 2, 3 follow the list, not the names.
- `titles_text_and_levels`: a title placeholder, a body with paragraphs at levels 0, 1 and 2, a
  text box, and a `buNone` paragraph → `title`, levels and bullets as the Behaviour says; a run
  split in three `a:t` and an `a:br` read as one line.
- `tables_and_pictures`: a 2×3 table and a picture with `descr="alpha chart"` and one with only a
  name.
- `notes_and_hidden_slides`: a notes slide with two paragraphs → `"first\nsecond"`; `show="0"` →
  `hidden`.
- `thumbnail_when_present`: a JPEG thumbnail → its base64 and `image/jpeg`; none → `None`.
- `zip_bomb_parts_are_refused`: a slide part that unpacks past `MAX_PART_BYTES` (a highly
  compressible stream) → `TooLarge`, read no further than the bound; a deck with 10,001 entries →
  `TooLarge`.
- `doctype_is_refused`: a slide with `<!DOCTYPE x [<!ENTITY a "aaaa">]>` → `Unreadable`.
- `missing_parts_fail_cleanly`: a slide rel pointing at a missing part and a ZIP that is not a
  deck → `Unreadable`; a notes target `../notesSlides/notesSlide1.xml` is found; a target
  `../../../x.xml` and an external one are ignored.
- `control_characters_are_removed`: `a\u{1}b\u{7}c` → `abc`; `\t` stays.

Rust, `app/src-tauri/tests/viewer_docs.rs`:

- `slides_dto_shapes`: a deck with a text, a table and a picture block serialises with `kind`
  tags `text`, `table` and `picture` and the spec's field names.

## Steps

- [ ] Write the tests above in a sparse worktree; run `cargo nextest run -p peroun-docs --test
  slides` and `cargo nextest run -p peroun --test viewer_docs`; they fail. Commit
  `test(P4-T09): …`.
- [ ] The bounded ZIP reader, the XML walk, the outline, the command.
- [ ] The tests pass; `cargo xtask check` passes.
- [ ] `feat(P4-T09): …`.
