---
id: P4-T25
title: "SQL through the query tool"
plan: plan-4b-viewers-follow-up
status: todo
depends_on: [P4-T24]
test_commit: null
feat_commit: null
---

# P4-T25: SQL through the query tool

Lane B, after P4-T24. Plan: `docs/plans/plan-4b-viewers-follow-up.md`; spec Section 3. Find the
owner's query tool (`duckdb`), check its version, let the owner choose it only through the core's
dialog, and run a query on a table's file with the tool locked after it loads that file; the
result becomes a result table.

## Files

- Modify: `app/src-tauri/src/viewer/query.rs`
- Create: `app/src-tauri/tests/fake-query-tool.mjs`: answers `--version` with
  `FAKE_TOOL_VERSION`; otherwise writes its arguments, its environment's names, its working folder
  and its whole standard input as one JSON line to `FAKE_TOOL_LOG`, then by `FAKE_TOOL_MODE`:
  `result` (prints the JSON array in `FAKE_TOOL_RESULT`), `error` (prints `Error: <text>` to
  standard error, exits 1), `hang`, `flood` (prints forever), `flood-err`, `spill` (creates a file
  under the `temp_directory` the prelude names)
- Tests: new `app/src-tauri/tests/viewer_query.rs` (with the fake tool through a `QueryToolState`
  the test builds, and a scratch folder under a temporary folder); the ignored
  `real_query_tool_lockdown` in the same file
- Changelog: `changelog.d/viewers-table-sql.added.md` ("Tables can be queried with SQL through
  your installed query tool, which runs locked to the one file.")

## Behaviour

- **Finding.** `tool_with` looks for `duckdb` (`duckdb.exe` on Windows) with
  `peroun_paths::find_program` on the login shell's PATH (the one the app already reads), unless the
  settings hold a chosen program, which wins when it still exists. It runs `<tool> --version`
  (5 s, argument list, the cleaned environment below) and parses the first `v<major>.<minor>.<patch>`;
  a version under `QUERY_TOOL_FLOOR` (P4-S2, E3) answers `usable: false` with `QUERY_TOO_OLD`. It
  checks whether the spreadsheet extension is installed by the probe's rule (P4-S2, E3; a file under
  the tool's extension folder in the owner's home, never by running `INSTALL`), giving
  `spreadsheet`. The answer is cached for the run; `query_tool_pick` opens the core's file dialog
  (an executable file), stores the canonical path in the settings and checks again;
  `query_tool_reset` clears it.
- **Sources.** `prelude(source, scratch, spreadsheet)` builds the spec's standard input: CSV and
  TSV with `read_csv('<path>', delim = '<d>', header = <true|false>)` (the view's delimiter and
  header), Parquet with `read_parquet('<path>')`, `.xlsx` and `.xlsm` with `LOAD excel;` and
  `read_xlsx('<path>', header = <h>)` only when `spreadsheet` (else `QUERY_NO_READER`); any other
  format `QUERY_NO_READER`. `'` in the path is doubled; a path holding a control character, a NUL
  or a newline answers `QUERY_BAD_PATH`. The `.safe_mode` line is there only if P4-S2 found it.
- **Running.** `query_with` checks the SQL (at most `QUERY_MAX_BYTES`; a line whose first
  non-blank character is `.` answers `refused` with `QUERY_DOT_LINE`), takes the table's source
  (`TableState::source_of`), checks the path against its root again, makes a new scratch folder
  under `scratch` with an empty `init.sql` and `tmp/`, and starts `<tool> -init <scratch>/init.sql
  -json` with the working folder the scratch folder, the environment `env` minus every name that
  starts with `PEROUN_` and every `profiles::PROVIDER_SWITCHES` name, stdin piped (the prelude, a
  line break, the owner's SQL, closed), stdout and stderr read on threads up to `QUERY_MAX_STDOUT`
  and `QUERY_MAX_STDERR`. Past either cap, past `timeout` (`QUERY_TIMEOUT` in the app), or on
  `stop_with`, the process (its tree on Windows, through a `kill_on_close` job) is killed; the
  answer is `error` with `QUERY_TOO_MUCH`, `QUERY_TIMED_OUT`, or `stopped`. The scratch folder is
  removed in every case.
- **Results.** Exit 0: the last JSON array on stdout (P4-S2's shape) becomes columns (the first
  object's keys in order) and rows (values as text: numbers as written, `null` as empty, nested
  values as compact JSON); past `QUERY_MAX_ROWS` rows the rest is dropped and `cut` is true. The
  rows go into `Table::from_rows` with the note "Query result", inserted in `TableState`, and the
  answer is `result` with its `TableInfo`. Exit non-zero: `error` with standard error's text cut to
  `QUERY_ERROR_SHOWN` characters.
- **Concurrency.** One query a table (a second answers `refused` "A query is already running for
  this table"); at most `QUERIES_MAX` at once ("Two queries are running; wait for one").

## Interfaces

Copied verbatim from P4-T21:

```rust
pub struct QueryDeps<'a> { pub tables: &'a TableState, pub tool: &'a QueryToolState,
    pub env: &'a [(String, String)], pub scratch: &'a Path, pub timeout: Duration }
pub fn tool_with(state: &QueryToolState, login_path: &OsStr, chosen: Option<&Path>) -> QueryTool;
pub fn query_with(deps: &QueryDeps<'_>, table_id: &str, sql: &str) -> Result<QueryOutcome, String>;
pub fn stop_with(deps: &QueryDeps<'_>, table_id: &str);
pub fn prelude(source: &TableSource, scratch: &Path, spreadsheet: bool)
    -> Result<String, &'static str>;
pub struct TableSource { pub path: PathBuf, pub root: PathBuf, pub format: TableFormat,
    pub delimiter: Option<char>, pub header: bool }
impl TableState {
    pub fn insert(&self, ops: Box<dyn TableOps>, source: Option<TableSource>) -> String;
    pub fn source_of(&self, table_id: &str) -> Option<TableSource>;
}
impl Table { pub fn from_rows(columns: Vec<Column>, rows: Vec<Row>, note: Option<String>) -> Table; }
```

`QueryTool` and `QueryOutcome` are the spec's types. The limits, `QUERY_TOOL_FLOOR` and the fixed
lines (`QUERY_TOO_OLD`, `QUERY_NO_READER`, `QUERY_BAD_PATH`, `QUERY_DOT_LINE`, `QUERY_TOO_MUCH`,
`QUERY_TIMED_OUT`, `QUERY_BUSY_TABLE`, `QUERY_BUSY`) are P4-T21's, in the frozen
`app/src-tauri/src/viewer/limits.rs`.

## Tests

All with the fake tool, a temporary home and scratch folder, and synthetic table files:

- `the_tool_is_found_on_the_login_path`: a fake `duckdb` in a temporary folder on the given PATH
  is found; none answers `found: false` with "No query tool found".
- `the_version_floor_is_checked`: `FAKE_TOOL_VERSION` at the floor is usable, one patch below is
  not, with `QUERY_TOO_OLD`; a version line that does not parse is not usable.
- `the_program_comes_from_the_dialog`: `query_tool_pick` with an injected dialog answer stores the
  canonical path and wins over the PATH; no command takes a program path from the page.
- `use_found_resets_the_choice`.
- `arguments_are_exact`: the log shows `-init <scratch>/init.sql -json` and nothing else, the
  working folder the scratch folder, and `init.sql` empty.
- `standard_input_is_the_locked_prelude`: the logged input equals `prelude(..)` + `\n` + the SQL;
  the lock lines come after the load line and before the owner's SQL, in the spec's order.
- `parquet_and_xlsx_preludes`, `xlsx_needs_the_installed_extension` (`spreadsheet` false answers
  `QUERY_NO_READER` and starts nothing).
- `dot_lines_are_refused`: `.shell x`, `.read y` after two spaces, and `SELECT 1;\n.output z`
  refused before any start (the log stays empty); `SELECT .5` on one line is run.
- `paths_are_quoted_and_checked`: a file named `al'pha.csv` gives `'al''pha.csv'`; a file moved out
  of its root after opening answers the viewer's refusal.
- `control_characters_in_paths_are_refused` (Unix: a name with `\n`).
- `results_become_a_table`: a result array of three objects gives three rows and the keys as
  columns; `table_rows` on the new table id answers them; numbers, `null` and nested values as the
  spec says.
- `results_are_cut_at_the_row_limit`: `QUERY_MAX_ROWS` + 1 objects give `cut: true` and N rows.
- `errors_show_their_first_characters`: an error of 5,000 characters shows 2,000.
- `output_caps_stop_the_run`: `flood` and `flood-err` stop with `QUERY_TOO_MUCH`, the process gone.
- `queries_stop_at_the_limit`: `hang` with a 2 s `timeout` answers `QUERY_TIMED_OUT`; the process
  (and on Windows its tree) is gone.
- `stop_ends_the_run`: `stop_with` during `hang` answers `stopped`.
- `one_query_a_table_two_at_once`.
- `the_tool_environment_is_clean`: with `PEROUN_X`, a provider switch and `PATH` in `env`, the log
  shows `PATH` only of those.
- `scratch_folders_are_removed`: after `result`, `error`, `hang` and `spill` runs the scratch
  folder is empty.
- `query_limits_hold_at_n_and_n_plus_one`: the SQL text, rows and output caps.
- `real_query_tool_lockdown` (`#[ignore]`, runs only when `PEROUN_QUERY_TOOL` names a program under
  `/tmp`, with a temporary `HOME`): P4-S2 E3's refusal list against the real tool through
  `query_with`; every one answers `error`; a granted CSV's stamp and bytes are unchanged after
  `COPY t TO '<its path>'`.

## Steps

- [ ] Test author (blind): the tests above and the fake tool, in the `test(P4-T25)` commit.
- [ ] Implementer: green without editing tests; `cargo xtask check`; the Windows kill path on the
  hosted runner; `real_query_tool_lockdown` run once by hand with the probe's tool in `/tmp`, its
  result in the commit message.
- [ ] Reviewer: spec compliance, the test diff empty, the gate.
