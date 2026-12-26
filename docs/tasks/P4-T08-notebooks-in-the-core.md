---
id: P4-T08
title: "Notebooks in the core"
plan: plan-4-viewers
status: done
depends_on: [P4-T02]
test_commit: d547eb4d76f364d4689021ff7928a43d6657a72b
feat_commit: 382bb5ae8d4f90b0d21bfbee5b546ba2d9693120
---

# P4-T08: Notebooks in the core

Lane D, first. The `peroun-docs` crate turns an nbformat 4 notebook into the bounded model the
notebook view shows: cells in order, the best output of each kind, no ANSI codes, and cuts with a
note past the bounds.

## Files

- Modify: `crates/peroun-docs/src/lib.rs` (the skeleton), `app/src-tauri/src/viewer/docs.rs` (the
  notebook half of the stub)
- Create: `crates/peroun-docs/src/{notebook,ansi}.rs`
- Tests: `crates/peroun-docs/tests/notebook.rs`, `app/src-tauri/tests/viewer_docs.rs` (its
  notebook tests); notebooks written inline by the tests, plus `fixtures/viewers/**` (read-only)
- Changelog: none (P4-T17 describes notebooks)

## Behaviour

- **Format.** JSON with `nbformat` 4 (any minor). `nbformat` below 4 → `TooOld` ("This notebook
  format is too old to show here"); anything that does not parse, or lacks `cells` →
  `Unreadable` ("This notebook could not be read").
- **Text fields.** `source`, output `text` and `data` values may be a string or a list of strings;
  lists are joined as they are (each item keeps its own line end).
- **Language.** `metadata.kernelspec.language`, else `metadata.language_info.name`, lower-case;
  `None` when absent.
- **Cells.** `markdown` with its `attachments` (each attachment's best image, as below);
  `code` with `execution_count` (`null` → `None`) and outputs; `raw`; any other cell type →
  `raw`. At most 2,000 cells; the rest are dropped and `truncated` is `true`.
- **Outputs.** `stream` → `Text` with `stdout` or `stderr` (another name → `None`).
  `execute_result` and `display_data` → the first present of `image/png`, `image/jpeg`,
  `image/gif` (base64 with whitespace removed, characters outside the base64 alphabet → the output
  becomes `Omitted`), `image/svg+xml` (text, base64-encoded by the core), `text/html` → `Html`,
  `text/markdown` → `Markdown`, `text/plain` → `Text` with no stream; none of them → `Omitted`
  with the bundle's media types, sorted. `error` → `Error` with `ename`, `evalue` and `traceback`,
  each with ANSI codes removed.
- **ANSI.** `strip_ansi` removes CSI sequences (`ESC [` … final byte), OSC sequences (`ESC ]` …
  `BEL` or `ESC \`), other two-byte `ESC` sequences and lone control characters except `\n` and
  `\t`.
- **Bounds.** A text, HTML or Markdown output over 1 MB is cut at a character boundary with
  `truncated` set; an image over 5 MB decoded, or past 20 MB of images in the notebook (so one
  JSON answer stays small), becomes `Omitted` with its media type and sets `truncated`.
- **Command.** `notebook_read(id)`: `granted(app, id)`, read at most 64 MB ("Too large to show
  here"), `read_notebook`, the DTO of P4-T02.

## Interfaces

```rust
// crates/peroun-docs/src/lib.rs re-exports these from notebook.rs and ansi.rs
pub const MAX_CELLS: usize = 2_000;
pub const MAX_OUTPUT_TEXT: usize = 1_000_000;
pub const MAX_IMAGE_BYTES: usize = 5 * 1024 * 1024;
pub const MAX_NOTEBOOK_IMAGES: usize = 20 * 1024 * 1024;
pub struct Notebook { pub language: Option<String>, pub cells: Vec<Cell>, pub truncated: bool }
pub enum Cell {
    Markdown { source: String, attachments: BTreeMap<String, Image> },
    Code { source: String, execution_count: Option<u64>, outputs: Vec<Output> },
    Raw { source: String },
}
pub struct Image { pub media_type: &'static str, pub data_base64: String }
pub enum Stream { Stdout, Stderr }
pub enum Output {
    Text { stream: Option<Stream>, text: String }, Image(Image), Html(String),
    Markdown(String), Error { name: String, value: String, traceback: Vec<String> },
    Omitted { media_types: Vec<String> },
}
pub enum NotebookError { Unreadable, TooOld }
impl NotebookError { pub fn message(&self) -> &'static str; }
pub fn read_notebook(bytes: &[u8]) -> Result<Notebook, NotebookError>;
pub fn strip_ansi(text: &str) -> String;
// app/src-tauri/src/viewer/docs.rs
pub fn notebook_read_with(path: &Path) -> Result<Notebook /* the DTO */, String>;
```

(`Debug`, `Clone`, `PartialEq` on every type.)

## Tests

Rust, `crates/peroun-docs/tests/notebook.rs`:

- `cells_in_order`: a markdown, a code and a raw cell come back in order with their kinds.
- `source_as_string_or_list`: `"a\nb"` and `["a\n", "b"]` give the same source.
- `language_from_metadata`: `kernelspec.language: "Python"` → `python`; only `language_info.name:
  "r"` → `r`; neither → `None`.
- `output_preference`: a bundle with `text/plain`, `text/html` and `image/png` → the PNG; with
  `text/plain` and `text/html` → `Html`; with `text/plain` only → `Text` without a stream; with
  `application/vnd.custom+json` only → `Omitted { media_types: ["application/vnd.custom+json"] }`.
- `stream_and_error_outputs`: stdout and stderr streams; an error with name, value and a
  traceback of two lines.
- `ansi_is_removed`: `"\u{1b}[0;31mValueError\u{1b}[0m"` → `"ValueError"`; an OSC link sequence and
  a lone `\u{7}` are removed; `\t` and `\n` stay.
- `attachments_in_markdown_cells`: `attachments: { "alpha.png": { "image/png": "<b64>" } }` →
  one `Image` under `alpha.png`.
- `svg_outputs_are_images`: an `image/svg+xml` text → an `Image` whose base64 decodes to it.
- `bounds_cut_and_say_so`: 2,001 cells → 2,000 and `truncated`; a 1.5 MB text output → cut at
  1 MB on a character boundary; a 6 MB image → `Omitted`; five 4.5 MB images → the fifth
  `Omitted`; base64 with `<` in it → `Omitted`.
- `old_or_broken_notebooks_fail_cleanly`: `nbformat` 3 → `TooOld`; `{}`, `[]` and invalid JSON →
  `Unreadable`.

Rust, `app/src-tauri/tests/viewer_docs.rs`:

- `notebook_dto_shapes`: a notebook with each cell kind and each output kind serialises with the
  spec's `kind` tags and camelCase names (`executionCount`, `mediaType`, `dataBase64`).

## Steps

- [ ] Write the tests above in a sparse worktree; run `cargo nextest run -p peroun-docs --test
  notebook` and `cargo nextest run -p peroun --test viewer_docs`; they fail. Commit
  `test(P4-T08): …`.
- [ ] The model, the reader, `strip_ansi`, the command.
- [ ] The tests pass; `cargo xtask check` passes.
- [ ] `feat(P4-T08): …`.
