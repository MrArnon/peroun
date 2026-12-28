---
id: P4-T25
title: "SQL through the query tool"
plan: plan-4b-viewers-follow-up
status: done
depends_on: [P4-T24]
test_commit: be180f9d93a122bd957834b48bb1138c44575da7
feat_commit: ccae5940f81422533ebccf44c1cfcc0de8f11547
---

# P4-T25: SQL through the query tool

Lane B, after P4-T24. Plan: `docs/plans/plan-4b-viewers-follow-up.md`; spec Section 3. Find the
owner's query tool (`duckdb`), check its version, let the owner choose it only through the core's
dialog, and run a query on a table's file with the tool locked after it loads that file; the
result becomes a result table.

## Files

- Modify: `app/src-tauri/src/viewer/query.rs`
- Test program: `crates/peroun-test-tools/fakes/fake_query_tool.rs` (replacing P4-T21's stub; a Rust
  program, so it runs with any environment and on Windows; `cargo xtask check` builds it and names
  it in `PEROUN_FAKE_QUERY_TOOL`, and each test copies it to `<tmp>/duckdb` or `<tmp>/duckdb.exe`):
  answers `--version` with `FAKE_TOOL_VERSION`; otherwise writes its arguments, its environment's
  names and values, its working folder and its whole standard input as one JSON line to
  `FAKE_TOOL_LOG`, then by `FAKE_TOOL_MODE`: `result` (prints `[{"l":"peroun-locked"}]`, then the
  JSON array in `FAKE_TOOL_RESULT`), `error` (prints `Error: <text>` to standard error, exits 1),
  `fail-prelude` (prints nothing to standard output, an error to standard error, exits 1),
  `no-sentinel` (prints only the result array, exits 0), `hang`, `flood` (prints forever),
  `flood-err`, `spill` (creates a file under the `temp_directory` the prelude names). The test
  reads `FAKE_TOOL_*` from the environment it passes in `QueryDeps.env`, so these names are
  chosen to pass `run_vars`
- Tests: new `app/src-tauri/tests/viewer_query.rs` (with the fake tool through a `QueryToolState`
  the test builds, a temporary home and config folder, and a scratch folder under a temporary
  folder); the ignored `real_query_tool_lockdown` in the same file
- Changelog: `changelog.d/viewers-table-sql.added.md` ("Tables can be queried with SQL through
  your installed query tool, which runs locked to the one file.")

## Behaviour

- **Finding.** `tool_with(state, login_path, chosen, home)` looks for `duckdb` (`duckdb.exe` on
  Windows) with `peroun_paths::find_program` on `login_path` (the login shell's PATH the app already
  reads), unless `chosen` (the `queryTool` of `viewers.json`) names a program, which wins when it
  still exists. It runs `<tool> --version`
  (5 s, argument list, the cleaned environment below) and parses the first `v<major>.<minor>.<patch>`;
  a version under `QUERY_TOOL_FLOOR` (1.2.0, the first with `.safe_mode`; P4-S2 E3) answers
  `usable: false` with `QUERY_TOO_OLD`. It
  checks whether the spreadsheet extension is installed by the probe's rule (P4-S2, E3; a file under
  the tool's extension folder in `home`, never by running `INSTALL`), giving `spreadsheet`. The
  answer is cached for the run. `pick_with(.., pick)` calls `pick` (the app passes the core's file
  dialog for an executable file; tests a closure), and when it answers a path stores its canonical
  form through `prefs::save` and checks again; `reset_with` clears it the same way. The
  `query_tool_pick` and `query_tool_reset` commands are these with the app's dialog, config folder
  and home.
- **Sources.** `prelude(source, scratch, spreadsheet)` builds the spec's standard input: CSV and
  TSV with `read_csv('<path>', delim = '<d>', header = <true|false>)` (the view's delimiter and
  header), Parquet with `read_parquet('<path>')`, `.xlsx` and `.xlsm` with `LOAD excel;` and
  `read_xlsx('<path>', header = <h>, ignore_errors = true)` only when `spreadsheet` (without it one
  error cell fails the load; P4-S2 E3) (else `QUERY_NO_READER`); any other
  format (`.xls`, `.xlsb`, `.ods` included) `QUERY_NO_READER`. Every interpolated value (the path,
  the scratch `tmp/` path, the delimiter) goes through `quote`, which doubles `'` and answers
  `QUERY_BAD_PATH` for a control character, a NUL or a line break. On Windows a path first goes
  through `read::plain_path` (Plan 4's `links::plain_form`, which drops the verbatim prefix of a
  drive and a UNC path); a path that still starts with `\\?\` answers `QUERY_BAD_PATH`. A
  source path holding `*`, `?` or `[` also answers `QUERY_BAD_PATH` (review ruling): the tool's
  readers take them as a pattern and could load files beside the granted one. The
  order is the spec's and the only one that runs on 1.2–1.4 and on 1.5 and later (P4-S2 E3): the
  explicit `SET` lines, then `.safe_mode`, then the sentinel `SELECT 'peroun-locked' AS l;`, always
  last.
- **Running.** `query_with` checks the SQL (at most `QUERY_MAX_BYTES`; a line whose first
  non-blank character is `.` answers `refused` with `QUERY_DOT_LINE`), takes the table's source
  (`TableState::source_of`), checks the path against its root again, makes a new scratch folder
  under `scratch` with an empty `init.sql` and `tmp/`, and starts `<tool> -init <scratch>/init.sql
  -bail -json` with the working folder the scratch folder, the environment
  `config::run::run_vars(env)` (Plan 8's rule: no Peroun or agent variables, no credential,
  endpoint, provider or nested-session variable, no secret-named variable and no secret-looking
  value), stdin piped (the prelude, a line break, the owner's SQL, closed), stdout and stderr read
  on threads up to `QUERY_MAX_STDOUT`
  and `QUERY_MAX_STDERR`. Past either cap, past `timeout` (`QUERY_TIMEOUT` in the app), or on
  `stop_with`, the process (its tree on Windows, through a `kill_on_close` job) is killed; the
  answer is `error` with `QUERY_TOO_MUCH`, `QUERY_TIMED_OUT`, or `stopped`. The scratch folder is
  removed in every case.
- **Results.** Exit 0: stdout's first JSON array must be the sentinel's (`[{"l":"peroun-locked"}]`),
  else the answer is `error` with `QUERY_NOT_LOCKED`; the last array after it (P4-S2's shape; none
  gives an empty result; 1.2.0 prints nothing for one) becomes columns and rows. Rows are read as
  ordered name and value pairs, duplicate names kept (the first row's names, in order, are the
  columns); values as text: numbers as their literal text, bare `NaN`, `Infinity` and `-Infinity`
  accepted as text, `null` as empty, nested values as compact JSON. Past `QUERY_MAX_ROWS`
  rows the rest is dropped and `cut` is true. The rows go into `Table::from_rows` with the note
  "Query result", inserted with `TableState::insert_result(table_id, ..)` (which closes the
  source's previous result), and the answer is `result` with its `TableInfo`. Exit non-zero:
  `error` with standard error's text, without the two `Failed to execute query "SET
  enable_external_access=false"` and `"SET lock_configuration=true"` lines 1.5 and later print for
  the redundant lock and without any `hint: -agent` line, cut to `QUERY_ERROR_SHOWN` characters.
  No flag is added for the tool's agent mode: `-json` keeps it off and `run_vars` drops its
  trigger variables.
- **Concurrency.** One query a table (a second answers `refused` "A query is already running for
  this table"); at most `QUERIES_MAX` at once ("Two queries are running; wait for one").

## Interfaces

Copied verbatim from P4-T21:

```rust
pub struct QueryDeps<'a> { pub tables: &'a TableState, pub tool: &'a QueryToolState,
    pub env: &'a [(String, String)], pub scratch: &'a Path, pub timeout: Duration }
pub fn tool_with(state: &QueryToolState, login_path: &OsStr, chosen: Option<&Path>, home: &Path)
    -> QueryTool;
pub fn pick_with(state: &QueryToolState, config_dir: &Path, login_path: &OsStr, home: &Path,
    pick: &dyn Fn() -> Option<PathBuf>) -> QueryTool;
pub fn reset_with(state: &QueryToolState, config_dir: &Path, login_path: &OsStr, home: &Path)
    -> QueryTool;
pub fn quote(value: &str) -> Result<String, &'static str>;
pub fn query_with(deps: &QueryDeps<'_>, table_id: &str, sql: &str) -> Result<QueryOutcome, String>;
pub fn stop_with(deps: &QueryDeps<'_>, table_id: &str);
pub fn prelude(source: &TableSource, scratch: &Path, spreadsheet: bool)
    -> Result<String, &'static str>;
pub struct TableSource { pub path: PathBuf, pub root: PathBuf, pub format: TableFormat,
    pub delimiter: Option<char>, pub header: bool }
impl TableState {
    pub fn insert(&self, ops: Box<dyn TableOps>, source: Option<TableSource>) -> String;
    pub fn source_of(&self, table_id: &str) -> Option<TableSource>;
    pub fn insert_result(&self, source_id: &str, ops: Box<dyn TableOps>) -> Result<String, String>;
}
impl Table { pub fn from_rows(columns: Vec<Column>, rows: Vec<Row>, note: Option<String>) -> Table; }
pub struct ViewerPrefs { pub query_tool: Option<PathBuf> }          // viewer/prefs.rs
pub fn load(config_dir: &Path) -> ViewerPrefs;
pub fn save(config_dir: &Path, prefs: &ViewerPrefs) -> io::Result<()>;
pub fn run_vars(source: &[(String, String)]) -> Vec<(String, String)>;   // config::run, Plan 8
```

`QueryTool` and `QueryOutcome` are the spec's types. The limits, `QUERY_TOOL_FLOOR` and the fixed
lines (`QUERY_TOO_OLD`, `QUERY_NO_READER`, `QUERY_BAD_PATH`, `QUERY_DOT_LINE`, `QUERY_TOO_MUCH`,
`QUERY_NOT_LOCKED`, `QUERY_TIMED_OUT`, `QUERY_BUSY_TABLE`, `QUERY_BUSY`) and `QUERY_SENTINEL` are
P4-T21's, in the frozen
`app/src-tauri/src/viewer/limits.rs`.

## Tests

All with the fake tool, a temporary home and scratch folder, and synthetic table files:

- `the_tool_is_found_on_the_login_path`: a fake `duckdb` in a temporary folder on the given PATH
  is found; none answers `found: false` with "No query tool found".
- `the_version_floor_is_checked`: `FAKE_TOOL_VERSION` at the floor is usable, one patch below is
  not, with `QUERY_TOO_OLD`; a version line that does not parse is not usable; the version is the
  first `v<major>.<minor>.<patch>` of the line (`v2.0.1 (Cyanoptera) 8d78114e90`,
  `v1.2.0 5f5512b827`, as P4-S2 E3 recorded).
- `the_program_comes_from_the_dialog`: `pick_with` with a `pick` closure answering a program
  stores its canonical path in the temporary config folder's `viewers.json` and it wins over the
  PATH; a closure answering `None` changes nothing; no command takes a program path from the page.
- `use_found_resets_the_choice`: `reset_with` after a pick clears `queryTool` and finds the PATH's
  tool again.
- `the_spreadsheet_extension_is_found_under_home`: with the probe's extension file under the
  temporary `home`, `spreadsheet` is true; without it, false; the owner's home is never read.
- `arguments_are_exact`: the log shows `-init <scratch>/init.sql -bail -json` and nothing else, the
  working folder the scratch folder, and `init.sql` empty.
- `standard_input_is_the_locked_prelude`: the logged input equals `prelude(..)` + `\n` + the SQL;
  the lock lines come after the load line and before the owner's SQL, in the spec's order.
- `parquet_and_xlsx_preludes`, `xlsx_needs_the_installed_extension` (`spreadsheet` false answers
  `QUERY_NO_READER` and starts nothing); an `.ods` source answers `QUERY_NO_READER` either way.
- `a_failed_prelude_stops_the_run`: `fail-prelude` answers `error` with the tool's text;
  `no-sentinel` answers `error` with `QUERY_NOT_LOCKED` and no result table is made.
- `dot_lines_are_refused`: `.shell x`, `.read y` after two spaces, and `SELECT 1;\n.output z`
  refused before any start (the log stays empty); `SELECT .5` on one line is run.
- `paths_are_quoted_and_checked`: a file named `al'pha.csv` gives `'al''pha.csv'`; a file moved out
  of its root after opening answers the viewer's refusal.
- `control_characters_in_paths_are_refused` (Unix: a name with `\n`).
- `verbatim_paths_are_plain_for_the_tool` (`#[cfg(windows)]`, hosted runner): a canonical
  `\\?\C:\…` path gives `read_csv('C:\…')`; a verbatim UNC path gives `\\server\share\…`; a
  `\\?\GLOBALROOT\…` path answers `QUERY_BAD_PATH`.
- `scratch_paths_are_quoted`: a scratch folder under a temporary folder named `o'name` gives
  `temp_directory = '<…>o''name<…>/tmp'`; a `'` delimiter gives `delim = ''''`; `quote` refuses a
  NUL, `\r` and `\n`.
- `results_become_a_table`: a result array of three objects after the sentinel gives three rows
  and the keys as columns; `table_rows` on the new table id answers them; numbers, `null` and
  nested values as the spec says; a second run on the same table closes the first result.
- `results_follow_the_tools_shapes` (P4-S2 E3's shapes): rows split by `,\n`; duplicate names in
  one object kept as two columns; bare `NaN`, `Infinity` and `-Infinity` read as text; a large
  integer keeps its literal text; no array after the sentinel's gives an empty result.
- `results_are_cut_at_the_row_limit`: `QUERY_MAX_ROWS` + 1 objects give `cut: true` and N rows.
- `errors_show_their_first_characters`: an error of 5,000 characters shows 2,000; the two
  redundant-lock lines and a `hint: -agent` line are dropped before the cut.
- `output_caps_stop_the_run`: `flood` and `flood-err` stop with `QUERY_TOO_MUCH`, the process gone.
- `queries_stop_at_the_limit`: `hang` with a 2 s `timeout` answers `QUERY_TIMED_OUT`; the process
  (and on Windows its tree) is gone.
- `stop_ends_the_run`: `stop_with` during `hang` answers `stopped`.
- `one_query_a_table_two_at_once`.
- `the_tool_environment_is_clean`: with `PEROUN_X`, a provider switch, a `CREDENTIAL_ENV` name, a
  name ending in `_TOKEN`, a variable whose value looks like a secret, and `PATH` in `env`, the log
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
  result in the commit message. Not run here: running the downloaded tool was refused in this environment,
  so the run moved to the owner as a P2-T16 row with the exact command.
- [ ] Reviewer: spec compliance, the test diff empty, the gate.
