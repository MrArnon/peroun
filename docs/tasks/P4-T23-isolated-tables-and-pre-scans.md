---
id: P4-T23
title: "Isolated tables in the host, and pre-scans"
plan: plan-4b-viewers-follow-up
status: todo
depends_on: [P4-T22]
test_commit: null
feat_commit: null
---

# P4-T23: Isolated tables in the host, and pre-scans

Lane A, after P4-T22. Plan: `docs/plans/plan-4b-viewers-follow-up.md`; spec Sections 4 and 5.
Peroun's own pre-scans for `.xls`, `.xlsb` and `.ods`; `open_isolated` for them; kind `table` for
the four isolated formats; the host's reader pool and the table that talks to a reader.

## Files

- Modify: `crates/peroun-tables/src/isolated.rs` (the `.xls`, `.xlsb` and `.ods` branches),
  `crates/peroun-tables/src/prescan/{mod,cfb,xls,xlsb,ods}.rs`,
  `app/src-tauri/src/viewer/{isolated,kind}.rs`
- Tests: new `crates/peroun-tables/tests/{prescan,isolated}.rs` (with the `reader` feature, from
  `fixtures/viewers-4b/tables/`), `app/src-tauri/tests/viewer_isolated.rs` (with the real reader
  through `PEROUN_READER`, which `cargo xtask check` sets to the program it built, and with
  `app/src-tauri/tests/fake-reader.mjs` for crashes, hangs and slow answers),
  `app/src-tauri/tests/fake-reader.mjs` (speaks the protocol; `FAKE_READER_MODE` = `crash-on-open`,
  `hang`, `slow-rows`, `echo`), and the updated kind tests in `app/src-tauri/tests/viewer_kinds.rs`
  (the four formats' rows change from `other` to `table`)
- Changelog: `changelog.d/viewers-isolated-tables.added.md` ("Parquet, legacy `.xls`, `.xlsb` and
  `.ods` files open as tables, read in a separate process.")

## Behaviour

### Pre-scans (`prescan::check`)

- **Compound file** (`cfb.rs`): the header's signature, sector shift 9 or 12, mini-sector shift 6;
  at most `CFB_MAX_SECTORS` sectors in the file and in the FAT; each chain walked with a visited
  set (a repeat is "The file could not be read"); a stream's declared size at most
  `CFB_MAX_STREAM`; the directory's entries walked the same way; the stream named `Workbook` (or
  `Book`) found or "not supported".
- **`.xls`** (`xls.rs`): the workbook stream read as `BIFF8` records (each at most 8,224 bytes,
  `CONTINUE` followed); at most `BIFF_MAX_RECORDS`; each `DIMENSIONS` record's rows × columns at
  most `SHEET_MAX_CELLS`; the `SST` record's unique count at most `SHARED_STRINGS_MAX`; `BOF`
  records of a version other than `BIFF8` answer "not supported".
- **`.xlsb`** (`xlsb.rs`): Plan 4's ZIP guards; each sheet part's `BrtWsDim` box at most
  `SHEET_MAX_CELLS`; `BrtBeginSst`'s count at most `SHARED_STRINGS_MAX`; records read by their
  variable-length type and size, each size at most 16 MiB.
- **`.ods`** (`ods.rs`): Plan 4's ZIP guards; `content.xml` streamed with `quick-xml` (no DTD, no
  entity), summing `number-rows-repeated` × `number-columns-repeated` over cells with a value or
  text, refused past `SHEET_MAX_CELLS`; a single repeat over `ODS_MAX_ROW_REPEAT` rows or
  `ODS_MAX_COL_REPEAT` columns that holds a value is refused.
- Refusals answer `TableError::TooLarge(SHEET_TOO_LARGE)`, or `Unreadable` for a broken structure.
  The pre-scan reads the opened handle, then rewinds it for the library.

### Opening and kinds

- `open_isolated` runs `prescan::check`, then the spreadsheet library on the same handle (its
  `.xls`, `.xlsb` and `.ods` readers, with Plan 4's page and sample budgets), and `Info.isolated`
  is `true`.
- `viewer/kind.rs`: the Parquet magic at the start and end, a compound file holding a `Workbook`
  or `Book` stream, a ZIP holding `xl/workbook.bin`, and a ZIP whose first entry `mimetype` holds
  `application/vnd.oasis.opendocument.spreadsheet` are kind `table` with the `TableFormat`
  `parquet`, `xls`, `xlsb` or `ods` (the `xls` value added by P4-T21); `ViewerFile` is unchanged.

### The host's pool (`viewer/isolated.rs`)

- `ReaderPool::open` starts `spec.program --serve` with `env_clear()` (plus `PEROUN_READER_LIMITS`
  only when `spec.limits_env` is set, which only tests do), its working folder the app's temporary
  folder, stdin and stdout piped, stderr read on a thread and dropped past `READER_STDERR_KEPT`;
  on Windows inside a `Job::kill_on_close()` with `limit_memory(READER_JOB_MAX)`. It waits for the
  `open` answer within `READER_START` + `READER_OPEN`.
- Each `ReaderTable` method sends one request and waits within `READER_PAGE` (rows, info) or
  `READER_LONG` (sort, filter, find); past it, or when the reader exits or answers a broken line,
  the reader is killed (the job on Windows) and the method answers `READER_FAILED` ("This file is
  too large or too damaged to read here"). A `TableError` answer passes through as its line.
- At most `READERS_MAX` live readers; a fifth open ends the least recently used, whose next call
  answers `READER_EVICTED` ("Closed to make room; Reload"). `sweep_idle` (every 60 s from the app)
  ends readers idle for `READER_IDLE`; the next call on such a table starts a reader again, reopens
  the file and replays the sheet, header, sort and filter it had.
- `close` sends `close`, waits 2 s, then kills.

## Interfaces

Copied verbatim from P4-T21:

```rust
pub enum IsolatedFormat { Parquet, Xls, Xlsb, Ods }
pub mod prescan { pub fn check(file: &mut File, format: IsolatedFormat) -> Result<(), TableError>; }
impl Table {
    #[cfg(feature = "reader")]
    pub fn open_isolated(path: &Path, root: &Path, format: IsolatedFormat)
        -> Result<Table, TableError>;
}
pub trait TableOps: Send {
    fn info(&self) -> Result<Info, String>;
    fn select_sheet(&mut self, sheet: usize) -> Result<(), String>;
    fn set_header(&mut self, header: bool) -> Result<(), String>;
    fn rows(&mut self, offset: u64, limit: usize) -> Result<Vec<Row>, String>;
    fn sort(&mut self, column: Option<usize>, descending: bool) -> Result<(), String>;
    fn find(&mut self, query: &str, from: Option<CellRef>, backwards: bool)
        -> Result<Option<CellRef>, String>;
    fn filter(&mut self, filter: Option<TableFilter>) -> Result<(), String>;
    fn close(&mut self);
}
pub struct ReaderSpec { pub program: PathBuf, pub limits_env: Option<String> }
impl ReaderPool {
    pub fn new(spec: ReaderSpec, now: Arc<dyn Fn() -> Instant + Send + Sync>) -> ReaderPool;
    pub fn open(&self, path: &Path, root: &Path, format: IsolatedFormat)
        -> Result<Box<dyn TableOps>, String>;
    pub fn one_shot(&self, op: Op, timeout: Duration) -> Result<serde_json::Value, String>;
    pub fn live(&self) -> usize;
    pub fn sweep_idle(&self);
}
pub fn open_isolated(tables: &TableState, pool: &ReaderPool, granted: &Granted,
    format: IsolatedFormat) -> Result<TableInfo, String>;
pub fn reader_program() -> Option<PathBuf>;
pub const READER_FAILED: &str = "This file is too large or too damaged to read here";
pub const READER_EVICTED: &str = "Closed to make room; Reload";
```

`one_shot` starts a reader that serves one request and ends (lane K's previews use it), within the
pool's count.

## Tests

- `forged_dimensions_are_refused` (an `.xls` whose `DIMENSIONS` declares 1,048,576 × 256),
  `looping_sector_chains_are_refused`, `sector_counts_are_bounded`, `stream_sizes_are_bounded`,
  `biff_records_are_bounded`, `shared_string_counts_are_bounded`, `xlsb_boxes_are_bounded`,
  `ods_repeat_bombs_are_refused`, `ods_single_repeats_are_bounded`: each hostile fixture refused by
  `prescan::check` before the library runs (a counting test allocator in the test binary shows
  under 16 MiB allocated).
- `honest_files_pass_the_pre_scans`: every honest `.xls`, `.xlsb` and `.ods` fixture passes and
  opens.
- `prescan_limits_hold_at_n_and_n_plus_one`: each pre-scan constant, with fixtures made by the test
  at N and N + 1.
- `xls_xlsb_ods_open_isolated`: sheets, header sniffing, dates and errors as Plan 4's `.xlsx`
  tests expect; `Info.isolated` true.
- `isolated_formats_are_tables` (kind tests): each format by its bytes, a misleading extension
  included; a `.xls`-named text file stays `code`.
- `isolated_tables_page_sort_and_find`: through the table commands on the real reader.
- `a_crashed_reader_answers_the_fixed_line` and `the_app_goes_on_after_a_reader_crash`: with the
  fake in `crash-on-open` and `echo` modes; after the crash another table opens.
- `slow_readers_are_killed_at_the_limit`: `hang` with an injected `READER_PAGE` of 2 s; the process
  is gone after.
- `readers_start_clean`: the fake in `echo` mode reports its environment (empty but
  `PEROUN_READER_LIMITS` when set), its arguments (`--serve` only) and its working folder.
- `pool_holds_at_most_four`, `idle_readers_end` (injected clock), `a_reopened_reader_returns_to_its_place`
  (sheet, header, sort and filter replayed), `closing_the_tab_ends_the_reader`.

## Steps

- [ ] Test author (blind): the tests above and the hostile fixtures the probe did not make (made by
  the tests), in the `test(P4-T23)` commit.
- [ ] Implementer: green without editing tests; `cargo xtask check`; `cargo xtask linux`; the
  Windows job path on the hosted runner.
- [ ] Reviewer: spec compliance, the test diff empty, the gate.
