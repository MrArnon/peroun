---
id: P4-T06
title: "Tables: Parquet, sort, find and commands"
plan: plan-4-viewers
status: done
depends_on: [P4-T05]
test_commit: 09fdd356e22dbb19559f78eb84af96eb8a2e5da2
feat_commit: 7edf549170388a406d8004d9dd025a3cbab96c38
---

# P4-T06: Tables: Parquet, sort, find and commands

Lane B, second. `.parquet` files join the table model; any table sorts by one column and finds
text; the core's table commands hold at most 16 open tables and run every read on a guarded worker
thread.

## Files

- Modify: `crates/peroun-tables/src/lib.rs`, `crates/peroun-tables/src/open.rs` (the reader
  choice), `app/src-tauri/src/viewer/tables.rs` (the stub)
- Create: `crates/peroun-tables/src/{parquet_table,sort,find}.rs`
- Tests: `crates/peroun-tables/tests/{parquet,sort_find}.rs`,
  `app/src-tauri/tests/viewer_tables.rs`; `.parquet` files written by the tests with the crate's own
  writer, and `fixtures/viewers/epsilon-brotli.parquet` from P4-S1 (read-only; the folder also
  holds `epsilon-{snappy,zstd,gzip,lz4}.parquet` with the same 30 rows in two row groups)
- Changelog: none (P4-T14 describes tables)

## Behaviour

- **Parquet.** Opened by the `PAR1` magic whatever the name. Columns come from the schema's
  top-level fields: integers and decimals → `Number`, dates and timestamps → `Date`, booleans →
  `Bool`, strings and bytes → `Text`, lists, maps and groups → `Mixed`. `rows` comes from the
  metadata at once (`counting` is `false`). Values: numbers as written, dates `YYYY-MM-DD`,
  timestamps `YYYY-MM-DD HH:MM:SS` (UTC, with fractions when present), bytes as `0x…` hex up to
  64 bytes then `…`, nested values as compact JSON built with `serde_json` from the record
  fields (the crate's `json` feature stays off), nulls `None`. `rows(offset, limit)` finds the row
  group holding `offset` from the metadata and reads only what it needs. `Table::open` checks
  every column chunk's codec in the metadata: brotli, or any codec not built in, refuses the file
  with `UnsupportedCodec` ("This compression is not supported here") before reading data. A read
  ends at the first `Err` from the row iterator and answers `Unreadable`: once a column chunk
  fails, the iterator answers the same error for every later call (P4-S1: still after 100,000), so
  a loop that skips errors never ends.
- **Sort.** `sort(Some(c), descending)` orders all rows of the current sheet by column `c`;
  `sort(None, _)` returns to the file's order. Numbers compare as numbers, `Date` columns as their
  text (ISO order), others by Unicode code points after ASCII case-folding; empty cells go last
  in both directions; ties keep the file's order. It waits for the CSV count, reads only that
  column's values as keys (an `f64` for a `Number` column, else the first 64 bytes of the text,
  cut at a character boundary; rows whose keys tie beyond that keep the file's order), and keeps a
  `u32` row-number permutation; `rows` then reads through it. At 5,000,000 rows that is about
  400 MB at most for text keys and 60 MB for numbers. More than `SORT_MAX_ROWS` rows →
  `TooManyToSort` ("Too many rows to sort"). `info().sort` reports the order. A new header choice
  or sheet clears the sort.
- **Find.** `find(query, from, backwards)`: case-insensitive (Unicode simple case folding)
  substring search over the shown order, row by row, left to right. With `from` set it starts at
  the cell after `from` (before it when backwards); with `None` it starts at the first cell
  (the last when backwards), that cell included. `None` at the end, without wrapping. An empty
  query answers `None`.
- **Commands** (`viewer/tables.rs`). `table_open(id)`: `granted(app, id)` → `Table::open` → a new
  `tableId` (random, 32 hex characters) in `TableState`; at most 16 open, the least recently used
  closed first. `table_status`, `table_select_sheet`, `table_rows` (limit clamped to 500),
  `table_sort`, `table_set_header`, `table_find`, `table_close` act on the table by id ("This table
  is closed" for an unknown one). Each runs on the blocking pool under `catch_unwind`; a panic (a
  malformed file deep in a reader) answers "The file could not be read" and closes that table.
  The DTOs carry the model: `format` and column types lower-case, `delimiter` as a one-character
  string, `sort` as `{ column, descending }`.

## Interfaces

```rust
// peroun-tables
impl Table {
    pub fn sort(&mut self, column: Option<usize>, descending: bool) -> Result<(), TableError>;
    /// `sort` with `SORT_MAX_ROWS` replaced by `limit`.
    pub fn sort_with_limit(&mut self, column: Option<usize>, descending: bool, limit: u64)
        -> Result<(), TableError>;
    pub fn find(&mut self, query: &str, from: Option<(u64, usize)>, backwards: bool)
        -> Result<Option<(u64, usize)>, TableError>;
}
// app/src-tauri/src/viewer/tables.rs (DTOs as P4-T02 declared them)
pub const MAX_OPEN_TABLES: usize = 16;
impl TableState {
    pub fn open_with(&self, path: &Path) -> Result<TableInfo, String>;
    pub fn status_with(&self, table_id: &str) -> Result<TableInfo, String>;
    pub fn select_sheet_with(&self, table_id: &str, sheet: u32) -> Result<TableInfo, String>;
    pub fn rows_with(&self, table_id: &str, offset: u64, limit: u32) -> Result<TableRows, String>;
    pub fn sort_with(&self, table_id: &str, column: Option<u32>, descending: bool)
        -> Result<TableInfo, String>;
    pub fn set_header_with(&self, table_id: &str, header: bool) -> Result<TableInfo, String>;
    pub fn find_with(&self, table_id: &str, query: &str, from: Option<CellRef>, backwards: bool)
        -> Result<Option<CellRef>, String>;
    pub fn close_with(&self, table_id: &str);
}
/// Runs `f`, turning a panic into the fixed error.
pub fn guarded<T>(f: impl FnOnce() -> Result<T, String> + std::panic::UnwindSafe)
    -> Result<T, String>;
```

## Tests

Rust, `crates/peroun-tables/tests/parquet.rs`, files written with `parquet`'s own writer:

- `parquet_schema_and_rows`: int64, double, utf8, bool, date32 and timestamp columns → their
  `ColumnType`s and values as the Behaviour says; `rows` from the metadata, not counting.
- `parquet_codecs`: the same rows written uncompressed and with snappy, zstd, gzip and lz4 read the
  same.
- `brotli_is_refused`: the P4-S1 fixture → `Table::open` answers `UnsupportedCodec`, whose
  message is "This compression is not supported here".
- `nested_values_as_json`: a list of ints and a struct `{a, b}` → `[1,2]` and `{"a":1,"b":"x"}`.
- `parquet_pages_across_row_groups`: three row groups of 1,000 rows → `rows(999, 3)` spans two.

Rust, `crates/peroun-tables/tests/sort_find.rs`, on CSV and `.parquet` tables made by the tests:

- `sort_numbers_dates_and_text`: `10, 9, 100` sorts `9, 10, 100`; dates in ISO order; text
  `b, A, a` sorts `A, a, b` (stable); descending reverses.
- `empty_cells_sort_last`: in both directions.
- `sort_is_bounded`: `sort_with_limit(Some(0), false, 10)` on an 11-row table →
  `TooManyToSort`; on a 10-row table it sorts.
- `sort_back_to_file_order`: `sort(None, false)` restores the file's order; `info().sort` is `None`.
- `find_forwards_and_backwards`: with a match in the first cell, `find(q, None, false)` finds it;
  three matches found in order from there, and in reverse with `find(q, None, true)`; matching
  ignores case (`Ä` finds `ä`).
- `find_does_not_wrap`: after the last match → `None`; an empty query → `None`.

Rust, `app/src-tauri/tests/viewer_tables.rs`:

- `state_keeps_sixteen_tables`: opening 17 closes the least recently used; using one keeps it.
- `a_panicking_reader_answers_the_fixed_error`: `guarded(|| panic!("x"))` answers "The file could
  not be read".
- `page_limit_is_clamped`: `rows_with(id, 0, 10_000)` answers at most 500 rows.
- `table_dto_shapes`: a CSV table's `TableInfo` serialises with `format: "csv"`, `delimiter: ","`,
  column types lower-case and `sort: null`; after a sort, `{ "column": 1, "descending": true }`.

## Steps

- [ ] Write the tests above in a sparse worktree; run `cargo nextest run -p peroun-tables` and
  `cargo nextest run -p peroun --test viewer_tables`; they fail. Commit `test(P4-T06): …`.
- [ ] The Parquet reader; sort and find; the state and commands with `guarded`.
- [ ] The tests pass; `cargo xtask check` passes.
- [ ] `feat(P4-T06): …`.
