---
id: P4-T22
title: "The reader program"
plan: plan-4b-viewers-follow-up
status: todo
depends_on: [P4-T21]
test_commit: null
feat_commit: null
---

# P4-T22: The reader program

Lane A. Plan: `docs/plans/plan-4b-viewers-follow-up.md`; spec Section 4. `peroun-reader` serves
one table file over its protocol, within memory, time and line limits, and opens only granted
files by `peroun-tables`' grant rules.

## Files

- Modify: `crates/peroun-reader/src/{serve,memory,open}.rs`, the Parquet branch of
  `crates/peroun-tables/src/isolated.rs` (P4-T23 adds the others), the `limit_memory` method in
  `crates/peroun-winproc/src/windows.rs`
- Tests: new `crates/peroun-reader/tests/{serve,memory,grant,tree}.rs` (they run the program cargo
  builds, `env!("CARGO_BIN_EXE_peroun-reader")`, with fixtures from `fixtures/viewers-4b/tables/`
  and Plan 4's `fixtures/viewers/`); `crates/peroun-winproc/tests/job_memory.rs`
  (`#[cfg(windows)]`). The test author deletes `crates/peroun-reader/tests/stubs_a.rs` in the
  `test(P4-T22)` commit
- Changelog: none (P4-T23 adds the user-visible line)

## Behaviour

- **Start.** `serve::main` reads `Limits::from_env(std::env::var("PEROUN_READER_LIMITS").ok())`,
  calls `memory::apply` before reading anything (the cap's limit set to `limits.heap`; on Linux
  `setrlimit(RLIMIT_AS, address_space)`; elsewhere nothing more), then `serve` on locked stdin and
  stdout. A failure to apply the limits exits 3 before any request.
- **Loop.** One request a line, answered in order, one answer a line, flushed. `open` opens one
  table (a second `open` closes the first); `info`, `selectSheet`, `setHeader`, `rows`, `sort`,
  `find`, `filter` act on it as the `Table` methods do, answering the `peroun-tables` values as
  JSON (`Info` with `isolated: true`); `close` answers `{}` and exits 0; stdin closed exits 0. A
  request before `open` answers "The file could not be read". `thumbnail` calls
  `thumbnail::answer` (lane K) and answers base64 PNG.
- **Errors.** A `TableError` answers its `message()`. A line over `limits.line` or not JSON exits 4
  without answering. A panic is caught per request (`catch_unwind`) and answers "The file could
  not be read"; a failed allocation aborts the process, which is the contract (the host reports
  it).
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
  `ProcessMemoryLimit = bytes` on the job (keeping `KILL_ON_JOB_CLOSE`); P4-T23's pool calls it.

## Interfaces

Copied verbatim from P4-T21:

```rust
pub struct Limits { pub heap: usize, pub address_space: u64, pub start: Duration,
    pub open: Duration, pub page: Duration, pub long: Duration, pub line: usize,
    pub test: bool }
impl Limits { pub fn default() -> Limits; pub fn from_env(var: Option<&str>) -> Limits; }
pub struct Request { pub id: u64, #[serde(flatten)] pub op: Op }
pub enum Answer { Ok { id: u64, ok: serde_json::Value }, Err { id: u64, err: String } }
pub fn read_line(input: &mut impl BufRead, max: usize) -> Result<Option<Request>, LineError>;
pub fn write_answer(output: &mut impl Write, answer: &Answer) -> io::Result<()>;
pub mod serve { pub fn main(alloc: &'static Cap<System>) -> i32;
    pub fn serve(input: impl BufRead, output: impl Write, limits: &Limits) -> i32; }
pub mod memory { pub fn apply(alloc: &'static Cap<System>, limits: &Limits) -> io::Result<()>; }
pub mod thumbnail { pub fn answer(path: &Path, root: &Path, side: u32) -> Result<Vec<u8>, String>; }
pub mod open { pub fn check(path: &Path, root: &Path) -> Result<File, String>;
    pub fn open(path: &Path, root: &Path, format: IsolatedFormat) -> Result<Table, String>; }
impl Table {
    pub fn filter(&mut self, filter: Option<TableFilter>) -> Result<(), TableError>;
    #[cfg(feature = "reader")]
    pub fn open_isolated(path: &Path, root: &Path, format: IsolatedFormat)
        -> Result<Table, TableError>;
}
impl Job { pub fn limit_memory(&self, bytes: u64) -> io::Result<()>; }  // peroun_winproc, Windows
```

`Op` is P4-T21's enum (`Open`, `Info`, `SelectSheet`, `SetHeader`, `Rows`, `Sort`, `Find`, `Filter`,
`Thumbnail`, `Close`, and `TestAllocate`, answered only when `Limits::test`), serialised with
`"op"` as its tag in camel case.

## Tests

- `serve_answers_each_request_in_order`: `open` a CSV-shaped Parquet fixture, then `info`, `rows`,
  `sort`, `find`, `close`, each answer's `id` matching, in order; `rows` with `limit` 10,000 answers
  at most `PAGE_MAX` rows.
- `bad_lines_end_the_reader`, `long_lines_end_the_reader` (with `PEROUN_READER_LIMITS` setting
  `line` to 1 KiB: a 1 KiB line is read, 1 KiB + 1 ends the reader with status 4),
  `stdin_closed_ends_the_reader`, `close_ends_the_reader`.
- `heap_cap_ends_the_reader`: with `heap` at 64 MiB, opening `fixtures/viewers-4b/tables/bomb.parquet`
  (a dictionary page that inflates past 64 MiB) ends the reader with a non-zero status within 60 s;
  the same file with the default limits answers an error or a page, never a hang.
- `smaller_limits_come_from_the_environment`, `larger_limits_are_ignored`: `Limits::from_env`
  takes 1 MiB but not 1 TiB; garbage gives the defaults.
- `address_space_is_limited_on_linux` (`#[cfg(target_os = "linux")]`): with `addressSpace` at
  256 MiB, the reader's `/proc/self/limits` (read through a `info` answer field P4-T21 reserves,
  `limitsSeen`) shows it, and a 512 MiB allocation request in the test-only op ends it.
- `job_limits_memory_on_windows` (`#[cfg(windows)]`, hosted runner): a child in a job with
  `limit_memory(256 MiB)` that commits 512 MiB is ended; the job's process list is empty after.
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

The `limitsSeen` field and the test-only allocation op exist only when the reader runs with
`PEROUN_READER_LIMITS` holding `"test": true`; the host never sets it (its environment is empty).

## Steps

- [ ] Test author (blind): the tests above, from this file and the spec; delete
  `crates/peroun-reader/tests/stubs_a.rs` in the same `test(P4-T22)` commit.
- [ ] Implementer: green without editing tests; `cargo xtask check`, `cargo xtask linux`; the
  Windows test on the hosted runner.
- [ ] Reviewer: spec compliance, `git diff <test_commit> HEAD -- <test paths>` empty, the gate.
