---
id: P4-T05
title: "Tables: CSV and spreadsheets"
plan: plan-4-viewers
status: done
depends_on: [P4-T02]
test_commit: aad801e576a8d0f2c529d4b7a9b40dbddcde1f5d
feat_commit: 00e8363c8d09d5a6a420df6e5f6046d97a8806c1
---

# P4-T05: Tables: CSV and spreadsheets

Lane B, first. The `peroun-tables` crate reads CSV and TSV of any size, with sniffed delimiter,
encoding and header, a background row index and random pages, and spreadsheets by sheet. P4-T06
adds `.parquet`, sorting, find and the commands.

## Files

- Modify: `crates/peroun-tables/src/lib.rs` (the skeleton)
- Create: `crates/peroun-tables/src/{model,open,csv_table,sheet}.rs` (or a folder per reader)
- Tests: `crates/peroun-tables/tests/{csv,sheets}.rs`; tables made by the tests (`rust_xlsxwriter`
  for `.xlsx`, a ZIP with `content.xml` for `.ods`), plus `fixtures/viewers/**` (read-only)
- Changelog: none (P4-T14 describes tables)

## Behaviour

- **Open.** `Table::open(path)` picks the reader by extension (`.csv`, `.tsv`, `.tab`; `.xlsx`,
  `.xlsm`, `.xlsb`, `.ods`) or the `PAR1` magic (P4-T06), and answers within 100 ms for
  any CSV size: the first page is read at once and the rest is indexed on a background thread.
- **CSV delimiter.** Among `,`, `\t`, `;` and `|`, the one whose count per line is most consistent
  (and non-zero) across the first 64 KiB, outside quotes; ties go to `\t` for `.tsv` and `.tab`,
  else `,`. `Format::Tsv` when the delimiter is a tab.
- **Encoding.** A UTF-8 BOM is skipped (`"UTF-8"`); UTF-16 with a BOM is transcoded into memory
  up to 256 MB (`"UTF-16"`, else `TooLarge`); valid UTF-8 in the first 64 KiB (a cut character at
  the end allowed) → `"UTF-8"`; otherwise each field is decoded as Windows-1252 (`"Windows-1252"`).
- **Records.** Quoted fields may hold delimiters, doubled quotes and line breaks; CRLF and LF both
  end records; ragged rows are padded with `None` to the widest row of the sample (wider rows later
  widen the columns, and `info()` reports them); an empty field is `None`.
- **Header.** The first row is the header when every cell is non-empty text (not a number, date or
  truth value) and no two are equal. `set_header(false)` turns it into row 0 and names the columns
  `A`, `B`, … `Z`, `AA`; `set_header(true)` turns it back.
- **Types.** From up to 200 data rows per column: `Number` when every non-empty cell parses as a
  decimal number (optional sign, point, exponent), `Date` when every one is `YYYY-MM-DD` with an
  optional time, `Bool` for `true`/`false` in any case, `Text` when none of those, `Mixed` when
  more than one holds.
- **Index and pages.** The background thread records the byte position of every 256th record and
  counts rows; `info().counting` is `true` until it ends, and `info().rows` is the count so far.
  `rows(offset, limit)` (limit clamped to 500) seeks to the nearest indexed record at or before
  `offset` and reads forward; past the counted rows while counting it reads on from the last index
  point. Past the end it answers fewer rows (none at or after the end).
- **Spreadsheets.** `sheets` lists the sheet names in order, the first visible sheet selected;
  `select_sheet(n)` loads that sheet. Values: integers without a decimal point, floats in their
  shortest round-trip form, strings as they are, booleans `TRUE` and `FALSE`, dates `YYYY-MM-DD`
  (then a space and `HH:MM:SS` when not midnight; `calamine`'s `dates` feature, which honours the
  1904 date base), durations as `[h]:mm:ss`, errors as their text (`#DIV/0!`, `#N/A` …; in `.ods`
  the reader gives an error cell's cached value, often `0`, a known limit found by P4-S1), formulas
  as their cached value. The header rule applies to the sheet's first row; the used range's
  top-left cell is row 0, column 0.
- **Memory bounds, before any allocation.** An allocation that fails aborts the whole app, which
  no panic guard catches, so every bound is checked before the reader allocates:
  - ZIP-based files (`.xlsx`, `.xlsm`, `.xlsb`, `.ods`), from the central directory first: refused
    (`TooLarge`, "This file is too large to show here") when it holds more than 10,000 entries or
    declares more than 256 MiB unpacked in all, or when an entry declaring more than 16 MiB has a
    ratio above 100:1 of unpacked to packed size (small, highly repetitive sheet XML compresses far
    better than that and is fine).
  - Declared sizes are not trusted: before `calamine` opens the file, each part it will read (the
    workbook, its relationships, the shared strings, the styles, the chosen sheet; `content.xml`
    and `styles.xml` for `.ods`) is streamed through a counting reader that stops at its declared
    unpacked size + 1 and at the running total of 256 MiB; a part that inflates past either is
    refused as above. Nothing read is kept.
  - `.xlsx`, `.xlsm`, `.xlsb`: the sheet is read through `calamine`'s cells reader
    (`worksheet_cells_reader`), whose `dimensions()` are checked against `SHEET_MAX_CELLS` before
    any cell is collected (`TooLarge`, "This sheet is too large to show here"); a sheet without a
    dimension element is counted while collecting and stopped at `SHEET_MAX_CELLS`. Cells go into
    a compact store, not a `Range`: per row, the offsets of its cells into one text arena of
    display strings, so a sheet costs about its text plus 8 bytes a cell. The arena is capped at
    `SHEET_MAX_TEXT_BYTES`.
  - `.ods`: `content.xml` is pre-scanned with `quick-xml` (streaming, nothing kept) to find what
    the reader would build: the box around the sheet's non-empty cells, where
    `table:number-columns-repeated` and `table:number-rows-repeated` count only for repeated cells
    and rows that hold a value; trailing empty rows and columns, however often repeated (as the
    common spreadsheet app writes them), add nothing. Past `WHOLE_SHEET_MAX_CELLS` the sheet is
    refused before `calamine` opens it.
  - Legacy `.xls` is not read (spec Decision 41): detection makes it `other`, and `Table::open`
    answers `Unsupported` for it.
- **Errors.** `TableError::message()` is a fixed phrase: `Unreadable` "The file could not be
  read", `TooLarge` "This sheet is too large to show here" or "This file is too large to show here",
  `Unsupported` "This table format is not supported here", `UnsupportedCodec` "This compression is
  not supported here" (P4-T06), `TooManyToSort` "Too many rows to sort" (P4-T06). A malformed file
  answers `Unreadable`, never a panic of this crate's own code.

## Interfaces

```rust
pub const PAGE_MAX: usize = 500;
pub const INDEX_EVERY: u64 = 256;
pub const SNIFF_BYTES: usize = 64 * 1024;
pub const TYPE_SAMPLE: usize = 200;
pub const SHEET_MAX_CELLS: u64 = 10_000_000;        // .xlsx, .xlsm, .xlsb (compact store)
pub const SHEET_MAX_TEXT_BYTES: u64 = 512 * 1024 * 1024;
pub const WHOLE_SHEET_MAX_CELLS: u64 = 5_000_000;   // .ods (held as a range)
pub const ZIP_MAX_ENTRIES: usize = 10_000;
pub const ZIP_MAX_UNPACKED: u64 = 256 * 1024 * 1024;
pub const ZIP_MAX_RATIO: u64 = 100;
pub const ZIP_RATIO_FLOOR: u64 = 16 * 1024 * 1024;  // the ratio applies to entries above this
pub const SORT_MAX_ROWS: u64 = 5_000_000;           // used by P4-T06

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Format { Csv, Tsv, Xlsx, Xlsm, Xlsb, Ods, Parquet }
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ColumnType { Text, Number, Date, Bool, Mixed }
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Column { pub name: String, pub kind: ColumnType }
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Info { pub format: Format, pub sheets: Vec<String>, pub sheet: usize,
    pub columns: Vec<Column>, pub rows: u64, pub counting: bool, pub header: bool,
    pub delimiter: Option<char>, pub encoding: Option<&'static str>,
    pub sort: Option<(usize, bool)>, pub note: Option<String> }
pub type Row = Vec<Option<String>>;
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TableError { Unreadable, TooLarge(&'static str), Unsupported, UnsupportedCodec,
    TooManyToSort }
impl TableError { pub fn message(&self) -> &'static str; }

pub struct Table { /* reader, index, sort order */ }
impl Table {
    pub fn open(path: &Path) -> Result<Table, TableError>;
    /// `open` with `SHEET_MAX_CELLS` replaced, for tests.
    pub fn open_with_limits(path: &Path, sheet_max_cells: u64) -> Result<Table, TableError>;
    pub fn info(&self) -> Info;
    pub fn select_sheet(&mut self, sheet: usize) -> Result<(), TableError>;
    pub fn set_header(&mut self, header: bool) -> Result<(), TableError>;
    pub fn rows(&mut self, offset: u64, limit: usize) -> Result<Vec<Row>, TableError>;
    /// Blocks until the background count ends; for tests and for sorting.
    pub fn wait_counted(&self);
}
pub fn sniff_delimiter(sample: &[u8], tsv_name: bool) -> char;
pub fn column_name(index: usize) -> String;          // 0 → "A", 26 → "AA"
```

`sort` and `find` are declared by P4-T06 in its own module.

## Tests

Rust, `crates/peroun-tables/tests/csv.rs`, on files the tests write in temporary folders:

- `sniffs_comma_tab_semicolon_and_pipe`: one sample per delimiter; quoted delimiters do not count.
- `extension_breaks_ties`: a one-column file → `\t` for `alpha.tsv`, `,` for `alpha.csv`.
- `quoted_fields_hold_delimiters_and_breaks`: `"a,b"`, `"say ""hi"""` and a field with `\r\n`
  inside come back whole; the row count is right.
- `encodings`: UTF-8 with a BOM, UTF-16 LE and BE with a BOM, and Windows-1252 (`caf\xe9`) each
  read `café` and report their encoding.
- `ragged_rows_are_padded`: rows of 3, 1 and 5 fields → 5 columns, padded with `None`.
- `header_guess`: `name,age` over numbers → header; `1,2` over numbers → no header; `a,a` → no
  header; an empty first cell → no header.
- `header_switch`: `set_header(false)` makes the first row row 0 and names columns `A`, `B`;
  `column_name(26)` is `AA`.
- `pages_while_counting`: a 1,000,000-row file opens within 5 s with `counting` `true` when
  checked at once, and `rows(0, 10)` is right before `wait_counted` returns. No tighter clock.
- `random_pages_after_counting`: after `wait_counted`, rows at offsets 0, 255, 256, 999,999 and
  random others equal a direct reading; `rows(1_000_000, 10)` is empty; a limit of 2,000 answers
  500.
- `crlf_rows`: CRLF and LF files give the same rows.
- `empty_file`: no columns, no rows, not counting after `wait_counted`, no error.

Rust, `crates/peroun-tables/tests/sheets.rs`:

- `xlsx_sheets_and_values`: two sheets made with `rust_xlsxwriter` → names in order; integers,
  floats (`0.1`), strings and booleans as the spec says; `select_sheet(1)` switches.
- `dates_errors_and_formulas`: a date at midnight and one with a time, `#DIV/0!` from a formula
  with its cached result written, and a formula `=1+2` with cached `3`.
- `ods_sheet`: an `.ods` made by the test (mimetype first, `content.xml` with two rows) reads its
  values.
- `sheet_cell_bound`: an `.xlsx` with one cell at `A1` and one at `XFD1048576` → `TooLarge`; the
  test reads it, on Linux, in a child process started through `sh -c "ulimit -v 1048576 && exec
  …"` (the test binary re-run with a filter; a failed `ulimit` fails the test), so allocating the
  range fails instead of passing by luck. On macOS, which does not enforce that limit, and on
  Windows it runs in process: a real over-allocation aborts the test binary, which the runner
  reports as a failure. Either way it must finish within 10 s.
- `ods_repeat_bomb_is_refused`: an `.ods` of 3 KB whose one row, holding a non-empty cell
  repeated 10,000 times, repeats 1,000,000 times → `TooLarge`, under the same limit.
- `ods_trailing_empty_repeats_open`: an `.ods` with three rows of values followed by
  `<table:table-row table:number-rows-repeated="1048570"><table:table-cell
  table:number-columns-repeated="1024"/></table:table-row>` opens with 3 rows and its real
  columns.
- `zip_bombs_are_refused`: an `.xlsx` whose `sharedStrings.xml` unpacks to 300 MiB from a few
  hundred KB (ratio and total) and one with 10,001 entries → `TooLarge`, before reading any part.
- `lying_zip_headers_are_caught`: an `.xlsx` whose `sharedStrings.xml` entry declares 1 KB
  unpacked but inflates to 300 MiB → `TooLarge`, with no more than declared + 1 bytes read from
  it.
- `repetitive_small_parts_pass_the_ratio`: an `.xlsx` whose 8 MiB sheet XML of styled empty cells
  compresses 500:1 opens (the ratio applies only above `ZIP_RATIO_FLOOR`).
- `sheet_without_dimension_is_counted`: an `.xlsx` sheet with no `<dimension>` and more cells than
  a test limit (through `open_with_limits`) → `TooLarge` while collecting.
- `xls_is_unsupported`: an OLE file named `alpha.xls` → `Unsupported`.
- `malformed_files_fail_cleanly`: a truncated `.xlsx`, a ZIP that is not a workbook and random
  bytes named `.xlsx` → `Unreadable`.

## Steps

- [ ] Write the tests above in a sparse worktree; run `cargo nextest run -p peroun-tables`; they
  fail. Commit `test(P4-T05): …`.
- [ ] The model, sniffing, the CSV reader with its index thread, the sheet reader.
- [ ] The tests pass; `cargo xtask check` passes.
- [ ] `feat(P4-T05): …`.
