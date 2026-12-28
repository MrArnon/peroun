---
id: P4-T23
title: "Isolated tables in the host, and pre-scans"
plan: plan-4b-viewers-follow-up
status: done
depends_on: [P4-T22]
test_commit: cd6c17ae951478534491f29be345c93f78bb7007
feat_commit: ffa808cfd115e641febefd3355d582fe93ff8fc3
---

# P4-T23: Isolated tables in the host, and pre-scans

Lane A, after P4-T22. Plan: `docs/plans/plan-4b-viewers-follow-up.md`; spec Sections 4 and 5.
Peroun's own pre-scans for `.xls`, `.xlsb` and `.ods`; `open_isolated` for them; kind `table` for
the four isolated formats; the host's reader pool and the table that talks to a reader.

## Files

- Modify: `crates/peroun-tables/src/isolated.rs` (the `.xls`, `.xlsb` and `.ods` branches),
  `crates/peroun-tables/src/{sheet,open}.rs` and `crates/peroun-tables/src/sheet/**` (the
  workbook formats behind `SheetTable`), `crates/peroun-tables/src/prescan/{mod,cfb,xls,xlsb,ods}.rs`,
  `app/src-tauri/src/viewer/{isolated,kind}.rs`
- Tests: new `crates/peroun-tables/tests/{prescan,isolated}.rs` (`#![cfg(feature = "reader")]`, run
  in the gate's second invocation, from `fixtures/viewers-4b/tables/`),
  `app/src-tauri/tests/viewer_isolated.rs` (with the real reader through `PEROUN_READER`, which
  `cargo xtask check` sets to the program it built; crashes, hangs and slow answers through the
  reader's test-only requests with `"test": true` in `ReaderSpec.limits_env`), and the updated kind
  tests in `app/src-tauri/tests/viewer_kinds.rs` (the four formats' rows change from `other` to
  `table`)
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
  The pre-scan reads the opened handle, then rewinds it for the library. `check` is
  `check_with_limits(file, format, &PrescanLimits::DEFAULT)`; the tests pass smaller limits, so a
  bound is checked at N and N + 1 with files of kilobytes, never the 512 MiB a real
  `CFB_MAX_SECTORS` + 1 file would take.

### Opening and kinds

- `isolated::open` runs `prescan::check`, then the spreadsheet library on the same handle (its
  `.xls`, `.xlsb` and `.ods` readers, with Plan 4's page and sample budgets) through `SheetTable`,
  which this task makes hold any of the library's workbook readers (`Format::{Xls, Xlsb, Ods}`
  added by P4-T21); `Table::open_isolated` (P4-T21's, in `api.rs`) sets `Info.isolated`.
- `viewer/kind.rs`: the Parquet magic at the start and end, a compound file holding a `Workbook`
  or `Book` stream, a ZIP holding `xl/workbook.bin`, and a ZIP whose first entry `mimetype` holds
  `application/vnd.oasis.opendocument.spreadsheet` are kind `table` with the `TableFormat`
  `parquet`, `xls`, `xlsb` or `ods` (the `xls` value added by P4-T21); `ViewerFile` is unchanged.

### The host's pool (`viewer/isolated.rs`)

- `ReaderPool::new` reads its waits once: `Limits::from_env(spec.limits_env.as_deref())`'s
  `start`, `open`, `page` and `long`, which are `READER_START`, `READER_OPEN`, `READER_PAGE` and
  `READER_LONG` unless a test's `limits_env` sets smaller whole seconds (`{"test": true, "page": 2}`).
  The text below names the constants; the pool uses these values.
- `ReaderPool::open` starts `spec.program --serve` with `env_clear()`, then the variables named in
  `READER_WINDOWS_ENV` copied from the app's environment when set (Windows; P4-S2 E8's set, none
  elsewhere), and `PEROUN_READER_LIMITS` only when `spec.limits_env` is set (which only tests do);
  its working folder the app's temporary
  folder, stdin and stdout piped, stderr read on a thread and dropped past `READER_STDERR_KEPT`;
  on Windows inside a `Job::kill_on_close()` with `limit_memory(READER_JOB_MAX)` and
  `limit_active_processes(1)`, the reader assigned to the job before its first request. It waits
  for the `open` answer within `READER_START` + `READER_OPEN`. A spec without a program answers
  `READER_MISSING` and starts nothing.
- Each `ReaderTable` method sends one request and waits within `READER_PAGE` (rows, info) or
  `READER_LONG` (sort, filter, find); past it, or when the reader exits or answers a broken line,
  the reader is killed (the job on Windows) and the method answers `READER_FAILED` ("This file is
  too large or too damaged to read here"). A `TableError` answer passes through as its line.
- At most `READERS_MAX` live readers; a fifth open ends the least recently used, whose next call
  answers `READER_EVICTED` ("Closed to make room; Reload"). `sweep_idle` (every 60 s from the app)
  ends readers idle for `READER_IDLE`; the next call on such a table starts a reader again, reopens
  the file and replays the sheet, header, sort and filter it had.
- `close` sends `close`, waits 2 s, then kills.
- `one_shot(op, timeout)` starts a reader as `open` does (same environment, job and limits),
  sends the one request, waits within `timeout`, then ends the reader (`close`, then kill); it
  counts toward `READERS_MAX` while it runs, and answers `READER_FAILED` on a crash or timeout.

## Interfaces

Copied verbatim from P4-T21:

```rust
pub enum IsolatedFormat { Parquet, Xls, Xlsb, Ods }
pub struct PrescanLimits { pub cfb_sectors: u64, pub cfb_stream: u64, pub biff_records: u64,
    pub sheet_cells: u64, pub shared_strings: u64, pub ods_row_repeat: u64,
    pub ods_col_repeat: u64 }
impl PrescanLimits { pub const DEFAULT: PrescanLimits; }
pub mod prescan {
    pub fn check(file: &mut File, format: IsolatedFormat) -> Result<(), TableError>;
    #[doc(hidden)]
    pub fn check_with_limits(file: &mut File, format: IsolatedFormat, limits: &PrescanLimits)
        -> Result<(), TableError>;
}
impl Table {
    #[cfg(feature = "reader")]
    pub fn open_isolated(path: &Path, root: &Path, format: IsolatedFormat)
        -> Result<Table, TableError>;
}
pub struct TablePage { pub rows: Vec<Row>, pub numbers: Vec<u64> }
pub use peroun_reader_protocol::CellRef;
pub trait TableOps: Send {
    fn info(&self) -> Result<Info, String>;
    fn select_sheet(&mut self, sheet: usize) -> Result<(), String>;
    fn set_header(&mut self, header: bool) -> Result<(), String>;
    fn rows(&mut self, offset: u64, limit: usize) -> Result<TablePage, String>;
    fn sort(&mut self, column: Option<usize>, descending: bool) -> Result<(), String>;
    fn find(&mut self, query: &str, from: Option<CellRef>, backwards: bool)
        -> Result<Option<CellRef>, String>;
    fn filter(&mut self, filter: Option<TableFilter>) -> Result<(), String>;
    fn close(&mut self);
}
pub struct ReaderSpec { pub program: Option<PathBuf>, pub limits_env: Option<String> }
impl Limits { pub fn from_env(var: Option<&str>) -> Limits; }   // bytes; whole seconds
pub struct Limits { pub heap: usize, pub address_space: u64, pub start: Duration,
    pub open: Duration, pub page: Duration, pub long: Duration, pub line: usize,
    pub preview_bytes: usize, pub test: bool }
pub const READER_WINDOWS_ENV: &[&str];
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
pub fn write_request(output: &mut impl Write, request: &Request) -> io::Result<()>;
pub fn read_answer(input: &mut impl BufRead, max: usize) -> Result<Option<Answer>, LineError>;
impl Job { pub fn limit_memory(&self, bytes: u64) -> io::Result<()>;
    pub fn limit_active_processes(&self, count: u32) -> io::Result<()>; }    // Windows
pub const READER_FAILED: &str = "This file is too large or too damaged to read here";
pub const READER_EVICTED: &str = "Closed to make room; Reload";
pub const READER_MISSING: &str = "This file needs Peroun's reader, which is missing; reinstall Peroun";
```

The `READER_*` limits are `peroun_reader_protocol::limits`'; the fixed lines are the host's
`viewer/limits.rs`. The test-only requests (`testCrash`, `testHang`, `testSlowRows`, `testEcho`)
and their answers are the spec's (Interfaces, The reader's protocol); a test sends them by
building a pool whose `limits_env` holds `{"test": true}` and calling the reader through it, or
through `one_shot`.

## Tests

- `forged_dimensions_are_refused` (an `.xls` whose `DIMENSIONS` declares 1,048,576 × 256),
  `looping_sector_chains_are_refused`, `sector_counts_are_bounded`, `stream_sizes_are_bounded`,
  `biff_records_are_bounded`, `shared_string_counts_are_bounded`, `xlsb_boxes_are_bounded`,
  `ods_repeat_bombs_are_refused`, `ods_single_repeats_are_bounded`: each hostile fixture refused by
  `prescan::check` before the library runs (a counting test allocator in the test binary shows
  under 16 MiB allocated).
- `honest_files_pass_the_pre_scans`: every honest `.xls`, `.xlsb` and `.ods` fixture passes and
  opens.
- `prescan_limits_hold_at_n_and_n_plus_one`: each `PrescanLimits` field, through
  `check_with_limits` with small limits (for example 64 sectors, 1,000 records) and files the test
  makes at N and N + 1; `PrescanLimits::DEFAULT` equals the constants.
- `xls_xlsb_ods_open_isolated`: sheets, header sniffing, dates and errors as Plan 4's `.xlsx`
  tests expect; `Info.isolated` true; Plan 4's `.xlsx` tests still pass.
- `isolated_formats_are_tables` (kind tests): each format by its bytes, a misleading extension
  included; a `.xls`-named text file stays `code`.
- `isolated_tables_page_sort_and_find`: through the table commands on the real reader;
  `TableRows.numbers` are the file's rows after a sort.
- `a_crashed_reader_answers_the_fixed_line` and `the_app_goes_on_after_a_reader_crash`: a reader
  sent `testCrash` answers `READER_FAILED` on the next call; another table opens after.
- `slow_readers_are_killed_at_the_limit`: `testHang` with `limits_env`
  `{"test": true, "page": 2}`; `READER_FAILED` within 10 s and the process is gone after.
  `testSlowRows` of 1 s with the same limit answers.
- `readers_start_clean`: `testEcho` shows an environment of exactly `PEROUN_READER_LIMITS` and,
  per system, the `READER_WINDOWS_ENV` names that are set in the test's own environment (none on
  macOS and Linux), the arguments `--serve` only and the app's temporary folder as the working
  folder.
- `pool_holds_at_most_four`, `idle_readers_end` (injected clock), `a_reopened_reader_returns_to_its_place`
  (sheet, header, sort and filter replayed), `closing_the_tab_ends_the_reader`.
- `one_shot_serves_one_request`: `one_shot(TestEcho)` answers and the reader is gone after; a
  `testHang` one-shot with a `timeout` argument of 2 s answers `READER_FAILED` within 10 s.
- `a_missing_reader_says_so`: a spec without a program answers `READER_MISSING` from `open` and
  `one_shot`.
- `pool_readers_run_in_a_limited_job` (`#[cfg(windows)]`, hosted runner): `testEcho`'s `limits`
  (`JobLimits` JSON) shows the job's process memory limit of `READER_JOB_MAX` and an
  active-process limit of 1 (the limits themselves are `job_limits_memory_on_windows` and
  `job_limits_processes_on_windows`, P4-T22).

## Steps

- [ ] Test author (blind): the tests above and the hostile fixtures the probe did not make (made by
  the tests), in the `test(P4-T23)` commit.
- [ ] Implementer: green without editing tests; `cargo xtask check`; `cargo xtask linux`; the
  Windows job path on the hosted runner.
- [ ] Reviewer: spec compliance, the test diff empty, the gate.
