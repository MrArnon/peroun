---
id: P4-T22
title: "The reader program"
plan: plan-4b-viewers-follow-up
status: done
depends_on: [P4-T21]
test_commit: 1782c74427e7940fafebe6b5fc585c8600272cae
feat_commit: f3e79359f22a3e971c89d9c3fca30144d95ae15a
---

# P4-T22: The reader program

Lane A. Plan: `docs/plans/plan-4b-viewers-follow-up.md`; spec Section 4. `peroun-reader` serves
one table file over its protocol, within memory, time and line limits, and opens only granted
files by `peroun-tables`' grant rules.

## Files

- Modify: `crates/peroun-reader/src/{serve,memory,open}.rs`, the Parquet branch of
  `crates/peroun-tables/src/isolated.rs` (P4-T23 adds the others),
  `crates/peroun-tables/src/parquet_table.rs` and new `crates/peroun-tables/src/parquet_table/**`
  (the positional chunk reader), the bodies of
  `Job::limit_memory`, `Job::limit_active_processes` and `current_job_limits` at the end of
  `crates/peroun-winproc/src/windows.rs` (one hunk; the rest of the file is frozen)
- Tests: new `crates/peroun-reader/tests/{serve,memory,grant,seal,seal_limit,tree}.rs` (they run
  the program cargo builds, `env!("CARGO_BIN_EXE_peroun-reader")`, with fixtures from
  `fixtures/viewers-4b/tables/` and Plan 4's `fixtures/viewers/`);
  `crates/peroun-winproc/tests/job_memory.rs` (`#[cfg(windows)]`),
  `crates/peroun-tables/tests/parquet_handle.rs` (Unix). The test author deletes
  `crates/peroun-reader/tests/stubs_a.rs` in the `test(P4-T22)` commit
- Changelog: none (P4-T23 adds the user-visible line)

## Behaviour

- **Start.** `serve::main` reads `Limits::from_env(std::env::var("PEROUN_READER_LIMITS").ok())`,
  calls `memory::apply` before reading anything (`Bounded`'s limit set to `limits.heap`; on Linux
  `setrlimit(RLIMIT_AS, address_space)`; elsewhere nothing more, as macOS refuses any finite
  `RLIMIT_AS` with `EINVAL` and the allocator is the bound there, P4-S2 E1), then `serve` on
  locked stdin and stdout. A failure to apply the limits exits 3 before any request.
  `READER_JOB_MAX` stays 1.5 GiB: the hosted runner's report found the job's memory limit holds
  (a child committing 512 MiB under 256 MiB ended after 240 MiB) and `READER_WINDOWS_ENV`
  `["SystemRoot"]` enough for the shell (P4-S2, the runner's results).
- **Loop.** One request a line (`read_request`), answered in order, one answer a line
  (`write_answer`), flushed. `open` opens one table; `info`, `selectSheet`, `setHeader`, `rows`,
  `sort`, `find`, `filter` act on it as the `Table` methods do, answering the spec's `ok` values
  (`Info` with `isolated: true`; `rows` a `TablePage` from `Table::rows` and `Table::row_numbers`);
  `close` answers `{}` and exits 0; stdin closed exits 0. A request before `open` answers "The
  file could not be read". `thumbnail` calls `thumbnail::answer(path, root, side,
  limits.preview_bytes)` (lane K) and answers `{ "png": <base64> }`.
- **Sealed after open.** After the first `open` succeeds and before its answer is written, the
  reader calls `memory::seal()`, in this order on Unix (P4-S2 E1): list the open descriptors
  (`/dev/fd` or `/proc/self/fd`, leaving out the descriptor the listing itself holds); open
  `/dev/null` read-only into every hole below the highest, so no closed slot stays free; then
  `setrlimit(RLIMIT_FSIZE, 0)` and `RLIMIT_NOFILE` at the highest + 1 (soft and hard), so no file
  grows and no file or socket opens; on Linux then `RLIMIT_NPROC` 0 and
  `prctl(PR_SET_NO_NEW_PRIVS)` (`nix`'s `process` feature). After the seal the reader closes no
  descriptor. Known limits, stated in the code's one comment: macOS can still start a program with
  inherited standard streams, `RLIMIT_NPROC` does not bind a reader run as root, and code running
  through a memory-safety bug can close a descriptor and reopen one; the seal stops logic bugs, not
  code execution. A failed seal exits 3. A second `open`
  answers "This reader serves one file" and changes nothing; the host never sends one (one reader a
  file).
- **Test-only requests**, answered only when `limits.test` (else "Not available"):
  `testAllocate` allocates and touches `bytes`; `testCrash` exits 101 without answering (nothing
  in the reader aborts, so no crash report is written); `testHang` sleeps without
  answering; `testSlowRows` sleeps `seconds` then answers the next `rows`; `testEcho` answers
  `ReaderEcho` (environment, arguments, working folder, and `limits`: `/proc/self/limits` on
  Linux, `getrlimit` of `RLIMIT_AS`, `RLIMIT_FSIZE` and `RLIMIT_NOFILE` on macOS,
  `serde_json::to_string(&peroun_winproc::current_job_limits()?)` on Windows); `testOpen` tries
  to open `path` for reading and answers whether it could.
- **Errors.** A `TableError` answers its `message()`. A line over `limits.line` or not JSON exits 4
  without answering. A panic is caught per request (`catch_unwind`) and answers "The file could
  not be read"; an allocation `Bounded` refuses ends the reader with `READER_OOM_EXIT` (86) and
  "reader: out of memory" on standard error, which is the contract (the host reports it).
- **Parquet after the seal.** Plan 4's `GroupReader` hands `Arc<File>` to the parquet crate, whose
  `ChunkReader for File` duplicates the descriptor for every column chunk; under the seal each
  duplicate fails with `EMFILE`. `parquet_table.rs` instead reads row groups through its own
  `ChunkReader` over the one shared `File`, with positional reads (`FileExt::read_at` on Unix,
  `FileExt::seek_read` on Windows, in a `#[cfg]` module) that never duplicate the descriptor and
  never move a shared cursor: `get_read` answers a `BufReader` over the positional reader and
  `get_bytes` reads exactly by offset (P4-S2 E1 measured it faster than Plan 4's reader). The in-process
  path (Plan 4's tests) uses the same reader and answers as before.
- **Time.** The reader does not time itself; the host does (P4-T23). `rows` limits are capped at
  `PAGE_MAX` whatever the request says.
- **Files.** `open::open(path, root, format)` refuses a relative path, a path not inside `root`
  after canonicalising both, a non-regular file, and (on Unix) a handle whose device and inode
  differ from the path's entry read without following a link, exactly as `peroun-tables`'
  `grant.rs` does (it calls it); then `Table::open_isolated`, whose Parquet branch this task
  writes on the feature build's existing reader (its row-group bounds kept); `.xls`, `.xlsb` and
  `.ods` answer "not supported" until P4-T23. The reader opens nothing else and
  writes nothing (no `File::create`, no `OpenOptions` with write in its source, checked by
  `reader_writes_nothing`).
- **Windows job.** `Job::limit_memory(bytes)` sets `JOB_OBJECT_LIMIT_PROCESS_MEMORY` with
  `ProcessMemoryLimit = bytes`, and `Job::limit_active_processes(count)` sets
  `JOB_OBJECT_LIMIT_ACTIVE_PROCESS` with `ActiveProcessLimit = count`, each keeping the job's
  other limits (`KILL_ON_JOB_CLOSE` included); P4-T23's pool calls both (`READER_JOB_MAX`, 1).
  `current_job_limits()` reads `JOBOBJECT_EXTENDED_LIMIT_INFORMATION` of the calling process's job
  (`QueryInformationJobObject` with a null handle): each limit `Some` when its flag is set, both
  `None` outside a job. `testEcho` answers it as `limits` on Windows, so `peroun-reader` itself
  stays without `unsafe`.

## Interfaces

Copied verbatim from P4-T21:

```rust
// peroun_reader_protocol
pub struct Limits { pub heap: usize, pub address_space: u64, pub start: Duration,
    pub open: Duration, pub page: Duration, pub long: Duration, pub line: usize,
    pub preview_bytes: usize, pub test: bool }
impl Limits { pub fn default() -> Limits; pub fn from_env(var: Option<&str>) -> Limits; }
pub struct Request { pub id: u64, #[serde(flatten)] pub op: Op }
pub enum Answer { Ok { id: u64, ok: serde_json::Value }, Err { id: u64, err: String } }
pub struct ReaderEcho { pub env: Vec<(String, String)>, pub args: Vec<String>, pub cwd: PathBuf,
    pub limits: String }
pub fn read_request(input: &mut impl BufRead, max: usize) -> Result<Option<Request>, LineError>;
pub fn write_answer(output: &mut impl Write, answer: &Answer) -> io::Result<()>;
pub fn write_request(output: &mut impl Write, request: &Request) -> io::Result<()>;
pub fn read_answer(input: &mut impl BufRead, max: usize) -> Result<Option<Answer>, LineError>;
// peroun_reader
pub mod alloc { pub struct Bounded; impl Bounded { pub const fn new() -> Bounded;
    pub fn set_limit(&self, bytes: usize) -> Result<(), ()>; pub fn allocated(&self) -> usize; } }
pub mod serve { pub fn main(alloc: &'static Bounded) -> i32;
    pub fn serve(input: impl BufRead, output: impl Write, limits: &Limits) -> i32; }
pub mod memory { pub fn apply(alloc: &'static Bounded, limits: &Limits) -> io::Result<()>;
    pub fn seal() -> io::Result<()>; }
pub mod thumbnail { pub fn answer(path: &Path, root: &Path, side: u32, max_bytes: usize)
    -> Result<Vec<u8>, String>; }
pub mod open { pub fn check(path: &Path, root: &Path) -> Result<File, String>;
    pub fn open(path: &Path, root: &Path, format: IsolatedFormat) -> Result<Table, String>; }
// peroun_tables
pub struct TablePage { pub rows: Vec<Row>, pub numbers: Vec<u64> }
impl Table {
    pub fn filter(&mut self, filter: Option<TableFilter>) -> Result<(), TableError>;
    pub fn row_numbers(&mut self, offset: u64, limit: usize) -> Result<Vec<u64>, TableError>;
    #[cfg(feature = "reader")]
    pub fn open_isolated(path: &Path, root: &Path, format: IsolatedFormat)
        -> Result<Table, TableError>;
}
// peroun_winproc, Windows
impl Job { pub fn limit_memory(&self, bytes: u64) -> io::Result<()>;
    pub fn limit_active_processes(&self, count: u32) -> io::Result<()>; }
pub struct JobLimits { pub process_memory: Option<u64>, pub active_processes: Option<u32> }
pub fn current_job_limits() -> io::Result<JobLimits>;  // the calling process's job
```

`Op` is P4-T21's enum (`Open`, `Info`, `SelectSheet`, `SetHeader`, `Rows`, `Sort`, `Find`, `Filter`,
`Thumbnail`, `Close`, and the test-only `TestAllocate`, `TestCrash`, `TestHang`, `TestSlowRows`,
`TestEcho`, `TestOpen`), serialised with `"op"` as its tag in camel case; the `ok` value of each is
the spec's table (Interfaces, The reader's protocol).

## Tests

- `serve_answers_each_request_in_order`: `open` a CSV-shaped Parquet fixture, then `info`, `rows`,
  `sort`, `find`, `close`, each answer's `id` matching, in order; `rows` with `limit` 10,000 answers
  at most `PAGE_MAX` rows, with `numbers` the file rows after the sort.
- `bad_lines_end_the_reader`, `long_lines_end_the_reader` (with `PEROUN_READER_LIMITS` setting
  `line` to 1 KiB: a 1 KiB line is read, 1 KiB + 1 ends the reader with status 4),
  `stdin_closed_ends_the_reader`, `close_ends_the_reader`.
- `heap_cap_ends_the_reader`: with `heap` at 64 MiB, opening `fixtures/viewers-4b/tables/bomb.parquet`
  (a dictionary page that inflates past 64 MiB) ends the reader with `READER_OOM_EXIT` within
  60 s and no signal; the same file with the default limits answers an error or a page, never a
  hang; with `test`, `testAllocate` of 128 MiB ends it the same way, and `testCrash` exits 101.
  No run writes a crash report: the tests set `HOME` to a temporary folder and check it stays
  empty.
- `smaller_limits_come_from_the_environment`, `larger_limits_are_ignored`: `Limits::from_env`
  takes 1 MiB but not 1 TiB; garbage gives the defaults.
- `test_requests_need_the_test_flag`: without `"test": true` every test-only request answers "Not
  available" and the reader goes on.
- `address_space_is_limited_on_linux` (`#[cfg(target_os = "linux")]`): with `addressSpace` at
  256 MiB and `test`, `testEcho`'s `limits` shows it, and `testAllocate` of 512 MiB ends the reader.
- `the_reader_is_sealed_after_open` (Unix): with `test`, after `open` of a fixture, `testOpen` of a
  second fixture answers `opened: false`, and `testEcho`'s `limits` shows a file size limit of 0
  and an open-file limit no higher than the reader's descriptors + 1 (Linux also shows
  `NoNewPrivs: 1` in `/proc/self/status`, which `testEcho` appends); the table still pages, sorts,
  finds and filters. Before `open`, `testOpen` answers `opened: true`. Linux shows `Max
  processes 0` in `limits`.
- `the_seal_fills_holes` (Unix, in `seal.rs`, in-process: nextest runs each test in its own
  process): with a descriptor closed below an open one, after `memory::seal()` opening a file and
  a socket both fail (P4-S2 E1's hole case).
- `the_open_file_limit_leaves_out_the_listing` (Unix, in-process, its own binary
  `seal_limit.rs`, added by the implementer): with every descriptor below the next one filled,
  after `memory::seal()` the open-file limit is the highest open descriptor + 1, so the
  descriptor that listed them is not counted, and opening a file fails.
- `sealed_parquet_reads_every_column` (Unix): after `open` of
  `fixtures/viewers-4b/tables/wide.parquet` (40 columns, 4 row groups), the sealed reader pages
  the first and the last row group, sorts on the last column and filters on a text column, each
  answer equal to the same request on an unsealed in-process table.
- `parquet_reads_never_duplicate_the_handle` (Unix, new
  `crates/peroun-tables/tests/parquet_handle.rs`): paging a 40-column Parquet table leaves the
  process's open-descriptor count where it was after `open`.
- `one_file_a_reader`: a second `open` answers "This reader serves one file" and the first table
  still answers `rows`.
- `job_limits_memory_on_windows` (`#[cfg(windows)]`, hosted runner): a child in a job with
  `limit_memory(256 MiB)` that commits 512 MiB is ended; the job's process list is empty after.
- `job_limits_processes_on_windows` (`#[cfg(windows)]`, hosted runner): a child in a job with
  `limit_active_processes(1)` cannot start a program (its start fails); `limit_memory` set after
  it keeps both limits.
- `job_limits_are_read_back` (`#[cfg(windows)]`, hosted runner, in
  `crates/peroun-reader/tests/memory.rs`, as it runs `CARGO_BIN_EXE_peroun-reader`): a reader in a
  job with both limits reports them through `current_job_limits` (`testEcho`'s `limits`, parsed as
  `JobLimits` JSON); a reader in a job without those limits reports both `None` (the runner's test
  process may itself be in a job, so "no job" is not a row).
- `reader_applies_the_grant_rules`: a relative path, `..` out of the root, a link out of the root,
  a FIFO (Unix), a folder and a file swapped for a link after the host's check are refused with
  "The file could not be read"; a granted fixture opens.
- `reader_writes_nothing`: the reader's sources hold no `File::create`, `OpenOptions` with `write`
  or `append`, `fs::write`, `fs::rename` or `fs::remove`; a run over every fixture leaves the
  fixture folder's listing and stamps unchanged.
- `reader_tree_has_no_network_crate`: `cargo metadata` for `peroun-reader` lists none of `tokio`,
  `async-std`, `hyper`, `reqwest`, `ureq`, `h2`, `rustls`, `native-tls`, `openssl`, `curl`, `socket2`,
  `mio`.
- `parquet_opens_in_the_reader`: Plan 4's Parquet fixtures (each codec, nested values) answer the
  rows Plan 4's feature tests expect.
- `brotli_is_not_supported`: the brotli fixture answers "This compression is not supported here".

The test-only requests exist only when the reader runs with `PEROUN_READER_LIMITS` holding
`"test": true`; the host never sets it (its environment is empty).

## Steps

- [ ] Test author (blind): the tests above, from this file and the spec; delete
  `crates/peroun-reader/tests/stubs_a.rs` in the same `test(P4-T22)` commit.
- [ ] Implementer: green without editing tests; `cargo xtask check`, `cargo xtask linux`; the
  Windows test on the hosted runner.
- [ ] Reviewer: spec compliance, `git diff <test_commit> HEAD -- <test paths>` empty, the gate.
