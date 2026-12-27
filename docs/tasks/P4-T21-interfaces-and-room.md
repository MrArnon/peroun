---
id: P4-T21
title: "Interfaces and room"
plan: plan-4b-viewers-follow-up
status: todo
depends_on: [P4-S2]
test_commit: null
feat_commit: null
---

# P4-T21: Interfaces and room

Lane 0, after P4-S2. Plan: `docs/plans/plan-4b-viewers-follow-up.md`; spec Interfaces, Limits and
Constraints. Every type, constant, fixed line, stub, command registration, slot, mount and budget
the lanes need, so the lanes start at once and never edit a shared file. P4-S2's rulings apply
first; where they changed a name or a number, this file and the spec say the new one.

## Files

- Create: `crates/peroun-reader/{Cargo.toml,src/lib.rs,src/limits.rs,src/protocol.rs,src/main.rs}`
  (real), `crates/peroun-reader/src/{serve,memory,open,thumbnail}.rs` (stubs),
  `crates/peroun-tables/src/{filter,memory_table,isolated}.rs` and
  `crates/peroun-tables/src/prescan/{mod,cfb,xls,xlsb,ods}.rs` (stubs),
  `crates/peroun-git/src/hunks.rs` (stub), `crates/peroun-docs/src/{layout,widgets}.rs` (stubs with
  their types), `crates/peroun-winproc/src/thumbnail.rs` (stub, `#[cfg(windows)]`),
  `app/src-tauri/src/viewer/{isolated,query,hunks,cmaps,cmap_names,preview,dropped}.rs`
  (stubs; `cmap_names.rs` real), `app/src-tauri/src/viewer/limits.rs` and
  `crates/peroun-docs/src/limits.rs` (real), `app/ui/src/viewer/review/{ReviewSlot.tsx,limits.ts}`,
  `app/ui/src/viewer/slides/{SlideViewSlot.tsx,limits.ts}`,
  `app/ui/src/viewer/table/{limits.ts,QueryToolSetting.tsx,sql/SqlBarSlot.tsx}`,
  `app/ui/src/viewer/html/limits.ts`, `app/ui/src/viewer/pdf/limits.ts`,
  `app/ui/src/viewer/system/SystemPreviewSlot.tsx`,
  `app/ui/src/workspace/drop/{PaneDrop.tsx,limits.ts}`, placeholder views
  `app/ui/src/viewer/review/ReviewParts.tsx`, `app/ui/src/viewer/slides/SlideView.tsx`,
  `app/ui/src/viewer/table/sql/SqlBar.tsx`, `app/ui/src/viewer/system/SystemPreview.tsx`,
  budgets `app/ui/lazy-chunks.d/{ReviewParts,SqlBar,SlideView,SystemPreview}.json`
- Modify: `app/src-tauri/src/changes.rs` (the hunk fingerprint field),
  `crates/peroun-tables/{Cargo.toml,src/lib.rs,src/model.rs}`, `crates/peroun-git/src/lib.rs`,
  `crates/peroun-docs/src/{lib.rs,ansi.rs,notebook.rs}` (the new output fields as empty values),
  `crates/peroun-winproc/{Cargo.toml,src/lib.rs,src/windows.rs}` (`Job::limit_memory` stub),
  `app/src-tauri/{Cargo.toml,tauri.conf.json,src/lib.rs,src/settings.rs}`,
  `app/src-tauri/src/viewer/{mod,tables,quicklook,docs}.rs` (routing, stubs called),
  `app/src-tauri/src/attachments/{mod,store}.rs` (`DropLog::claim` made reachable from the viewer),
  `app/ui/src/{api.ts,App.css}`, `app/ui/src/viewer/{types,openFile,viewerApi,ViewerView}.ts(x)`,
  `app/ui/src/workspace/{Workspace,Pane,SettingsView}.tsx`, `app/ui/vite.config.ts` (the map copy),
  `app/ui/lazy-chunks.d/{CodeView,TableView,HtmlView,PptxView,NotebookView,PdfView}.json` (the grown
  budgets), `xtask/src/{check,bundle}.rs` (the reader built before the app; the release check),
  `.github/workflows/{ci,release}.yml` (the reader per target, as P4-S2 E2 rules),
  `Cargo.lock`, `THIRD_PARTY_NOTICES.md`, `typos.toml` (new words only)
- Tests: new `crates/peroun-reader/tests/{protocol,stubs_a}.rs`,
  `crates/peroun-tables/tests/stubs_b.rs`, `crates/peroun-docs/tests/stubs_d.rs`,
  `app/src-tauri/tests/{interfaces_4b,stubs_4b_b,stubs_4b_c,stubs_4b_k,stubs_4b_l}.rs`,
  `app/ui/tests/interfaces-4b/**`; the stub files are the lanes' (plan, Lanes)
- Changelog: none (no user-visible change)

## Behaviour

### Room

Measure initial JS after the mounts. If it is over 0.11.0's 173,191 B plus the share P4-S2's M1
gave this task (about 200 B), move the part M1 named into a lazy chunk with its budget, so the plan
cap, 173,703 B, leaves P4-T36 its 300 B. Record the numbers in the commit message.

### The reader crate

- `Cargo.toml`: a library and the binary `peroun-reader`; dependencies `peroun-tables` (features
  `reader` and `parquet`), `serde`, `serde_json`, `base64`, `cap`; `nix` with `resource` on Linux;
  `peroun-winproc` on Windows. Workspace lints; no `unsafe`.
- `limits.rs`: every reader row of the spec's Limits table as a named constant, and
  `Limits::from_env(var: Option<&str>) -> Limits` that takes smaller values only from a JSON
  object (`heap`, `addressSpace`, `open`, `page`, `long`, `line`, and `test`, which turns on the
  test-only `testAllocate` op and the `limitsSeen` field of the `info` answer), real.
- `protocol.rs`: `Request`, `Op`, `Answer`, the line codec (`read_line(reader, max) ->
  Result<Option<Request>, LineError>`, `write_answer`), real and tested.
- `main.rs`: `#[global_allocator] static ALLOC: Cap<System> = Cap::new(System, usize::MAX);` and
  `fn main() { std::process::exit(peroun_reader::serve::main(&ALLOC)) }`; anything but the single
  argument `--serve` exits 2.
- `serve::main` (stub) answers every request `{ "err": "Not available yet" }` until stdin closes.

### Shipping the reader

As P4-S2's E2 rules: `bundle.externalBin` names `binaries/peroun-reader`; `cargo xtask check`
builds `peroun-reader` (debug) before anything builds the app and copies it to
`app/src-tauri/binaries/peroun-reader-<host triple>` (ignored by git); the release workflow builds
it per target in its own cargo invocation (`cargo build --release -p peroun-reader --target <t>`)
before the bundler runs; the app's own invocation never names it, so the app's features never
include `peroun-tables/parquet`. `xtask/src/bundle.rs` gains the release check
`app_tree_has_no_parquet`: `cargo tree -p peroun -e features --target <t>` holds no `parquet`
package and no `peroun-tables` feature `parquet` or `reader`.

`viewer::reader_program() -> Option<PathBuf>` (real, in `viewer/mod.rs`): `PEROUN_READER` when set
(tests), else `peroun-reader` (`.exe` on Windows) beside `std::env::current_exe()`, else `None`
("This file needs Peroun's reader, which is missing; reinstall Peroun").

### Types that grow

`TableFormat` gains `xls`; `TableInfo` gains `isolated`, `filtered` and `filtering`; `TableRows`
gains `numbers` (the file's row numbers of the rows sent); `Hunk` gains `fingerprint`; the notebook
output types gain their spans and the `widget` kind; `ViewerFile` is unchanged. `cap` is also a
dev-dependency of `peroun-tables`, for the pre-scan tests' counting allocator.

### Table routing (`viewer/tables.rs`, real)

`TableOps` with an implementation for `peroun_tables::Table` that calls its methods as Plan 4's
commands did, so every Plan 4 table test passes unchanged; `TableState` holds
`Box<dyn TableOps>` per table id and a `TableSource` per table (the granted path, its root and the
format) for SQL; `table_filter` calls `TableOps::filter`; `table_open` calls
`isolated::open_isolated` (lane A's stub answers "not supported") when the id's kind is `table`
and its format is isolated, which until lane A never happens (kind detection gives `other`).

### Stubs

Each answers `NOT_AVAILABLE` ("Not available yet") or the empty value named here, until its lane:
`isolated::{open_isolated, ReaderPool::*}` (A), `query::{query_with, stop_with, tool_with}` (B,
`tool_with` answers `found: false`), `Table::filter` (`Unsupported`), `Table::from_rows` (an empty
table), `filter::apply`, the pre-scans (pass), `hunks::hunk_revert_with` (C),
`peroun_git::hunks::{fingerprint, revert_text}` (an empty string; `Err(Moved)`),
`layout::read_layout` (`Err(Unreadable)`), `docs::{slides_layout_with, slides_media_with}` (D),
`widgets::resolve` (every widget `shown: false`, reason "Not available yet"), `ansi::spans` (`None`),
`cmaps::cmap_with` (H), `preview::{system_preview_with, linux_previewer, quick_look_linux}` (K;
`linux_previewer` answers `None`), `thumbnail::answer` (K, the no-preview line),
`dropped::open_dropped_with` (L), `Job::limit_memory` (A, `Ok(())` doing nothing).

### Fixed lines and host limits (`app/src-tauri/src/viewer/limits.rs`, real)

Every host row of the spec's Limits table, `QUERY_TOOL_FLOOR` (P4-S2, E3), `DROP_OPEN_MAX`
(mirroring the UI's), and the fixed lines: `READER_FAILED` ("This file is too large or too damaged
to read here"), `READER_EVICTED` ("Closed to make room; Reload"), `READER_MISSING` ("This file needs
Peroun's reader, which is missing; reinstall Peroun"), `QUERY_NO_TOOL` ("No query tool found"),
`QUERY_TOO_OLD` ("This query tool is too old for safe use here"), `QUERY_NO_READER` ("Your query
tool has no reader for this format here"), `QUERY_BAD_PATH` ("This file's path cannot be passed to
the query tool"), `QUERY_DOT_LINE` ("Lines starting with a dot are not run here"), `QUERY_TOO_MUCH`
("The query tool's answer is too long; add a LIMIT"), `QUERY_TIMED_OUT` ("The query took longer
than 60 s and was stopped"), `QUERY_BUSY_TABLE` ("A query is already running for this table"),
`QUERY_BUSY` ("Two queries are running; wait for one"), `REVERT_NEW_FILE` ("A new file cannot be
rejected here"), `REVERT_OUTSIDE` ("This file is not in a repository Peroun knows"), `DROP_AGAIN`
("Drop the file again"), `PREVIEW_NONE` ("The system has no preview for this file"),
`PREVIEW_FAILED` ("The previewer could not open this file"), `CMAP_UNKNOWN` ("Unknown character
map"), `CMAP_UNREADABLE` ("The character map could not be read"). `peroun-tables`' `lib.rs` holds
`FILTER_REFUSED` and `FILTER_TOO_MANY` ("Too many rows to filter"). The UI's lines (Section 1's
"Wait for the agent's turn to end" and the rest) live in the `limits.ts` of their view.

### Fingerprints and the close guard

- The host's `Hunk` (`app/src-tauri/src/changes.rs`) gains `fingerprint: String`, filled from
  `peroun_git::hunks::fingerprint` (lane C's stub answers `""` until then) wherever the host builds
  hunks (`git_file_diff`, `git_file_diff_full`); `api.ts`'s `Hunk` gains `fingerprint: string`.
- `ReviewSlotProps.guard` registers a check the viewer tab's close awaits, wired into the
  workspace's close path beside Plan 5's unsaved-text check.

### UI

- `api.ts` gains only `viewerOpenDropped` (the pane drop calls it from initial code); every other
  new wrapper lives in `viewer/viewerApi.ts`: `viewerHunkRevert`, `tableFilter`, `tableQuery`,
  `tableQueryStop`, `queryTool`, `queryToolPick`, `queryToolReset`, `slidesLayout`, `slidesMedia`,
  `viewerPdfCmap`, `viewerSystemPreview`.
- `openFile.ts`: `sendToSession` and `reviewSessions` (Interfaces), real in `Workspace.tsx`:
  `sendToSession` appends with a blank line to the draft through `sessionStore.setDraft`, focuses
  the session's chat tab (opening it in the focused pane if no tab shows it) and sets
  `composerFocus`; `reviewSessions` lists live sessions whose canonical `cwd` is the path's folder
  or an ancestor, the tab's `cwd` first, then by last activity.
- `ViewerView.tsx` mounts `SystemPreviewSlot` in the `other` branch and in the image view's
  undecodable state; passes `sendToSession`, `reviewSessions` and `agentBusy` to `CodeView`.
  `Pane.tsx` mounts `PaneDropTarget` (stub: renders nothing). `SettingsView.tsx` gains a
  "Viewers" section mounting `QueryToolSetting` (placeholder: "Query tool").
- `App.css`: 16 `--ansi-*` tokens per theme from the terminal's palette (`theme.ts`), each 4.5:1 on
  `--surface` in both themes (a token that fails is darkened or lightened and the change noted).
- `vite.config.ts` copies `node_modules/pdfjs-dist/cmaps/*.bcmap` and its licence into
  `assets/pdf-cmaps/`; `cmap_names.rs` lists the names, written from the folder by a script in
  xtask (`cargo xtask cmaps`), checked by `cmap_names_match_the_copied_files`.
- Budgets: `ReviewParts` 6, `SqlBar` 3, `SlideView` 8, `SystemPreview` 3; grown `CodeView` 18,
  `TableView` 13, `HtmlView` 6, `PptxView` 5, `NotebookView` 10, `PdfView` 11 (KiB gzip).
- `THIRD_PARTY_NOTICES.md`: `cap`, the Parquet crates the reader ships, and the character maps
  (BSD-3-Clause), with `cargo xtask notices` green.

## Interfaces

The spec's Shared types (TypeScript) are binding; Rust mirrors them in snake case with
`serde(rename_all = "camelCase")`. Every lane copies the signatures it uses verbatim.

### `peroun-reader`

```rust
pub struct Limits { pub heap: usize, pub address_space: u64, pub start: Duration,
    pub open: Duration, pub page: Duration, pub long: Duration, pub line: usize,
    pub test: bool }
impl Limits { pub fn default() -> Limits; pub fn from_env(var: Option<&str>) -> Limits; }
#[serde(tag = "op", rename_all = "camelCase")]
pub enum Op { Open { path: PathBuf, root: PathBuf, format: IsolatedFormat }, Info,
    SelectSheet { sheet: u32 }, SetHeader { header: bool }, Rows { offset: u64, limit: u32 },
    Sort { column: Option<u32>, descending: bool },
    Find { query: String, from: Option<CellRef>, backwards: bool },
    Filter { filter: Option<TableFilter> },
    Thumbnail { path: PathBuf, root: PathBuf, side: u32 }, Close,
    TestAllocate { bytes: u64 } }                // answered only when `Limits::test`
pub struct Request { pub id: u64, #[serde(flatten)] pub op: Op }
pub enum Answer { Ok { id: u64, ok: serde_json::Value }, Err { id: u64, err: String } }
pub enum LineError { TooLong, NotJson, Io }
pub fn read_line(input: &mut impl BufRead, max: usize) -> Result<Option<Request>, LineError>;
pub fn write_answer(output: &mut impl Write, answer: &Answer) -> io::Result<()>;
pub mod serve { pub fn main(alloc: &'static Cap<System>) -> i32;
    pub fn serve(input: impl BufRead, output: impl Write, limits: &Limits) -> i32; }
pub mod memory { pub fn apply(alloc: &'static Cap<System>, limits: &Limits) -> io::Result<()>; }
pub mod thumbnail { pub fn answer(path: &Path, root: &Path, side: u32) -> Result<Vec<u8>, String>; }
pub mod open { pub fn check(path: &Path, root: &Path) -> Result<File, String>;
    pub fn open(path: &Path, root: &Path, format: IsolatedFormat) -> Result<Table, String>; }
```

### `peroun-tables`

```rust
pub enum IsolatedFormat { Parquet, Xls, Xlsb, Ods }       // model.rs, serde lower case
pub enum FilterOp { Contains, NotContains, Equals, NotEquals, StartsWith, Empty, NotEmpty,
    Eq, Ne, Lt, Le, Gt, Ge, Between }
pub struct ColumnCondition { pub column: usize, pub op: FilterOp, pub value: Option<String>,
    pub value2: Option<String> }
pub struct TableFilter { pub any: Option<String>, pub columns: Vec<ColumnCondition> }
// Info gains: pub isolated: bool, pub filtered: Option<u64>, pub filtering: bool
pub const FILTERS_MAX: usize = 16; pub const FILTER_VALUE_MAX: usize = 1024;
pub const FILTER_MAX_ROWS: u64 = SORT_MAX_ROWS;
impl Table {
    pub fn filter(&mut self, filter: Option<TableFilter>) -> Result<(), TableError>;
    pub fn from_rows(columns: Vec<Column>, rows: Vec<Row>, note: Option<String>) -> Table;
    #[cfg(feature = "reader")]
    pub fn open_isolated(path: &Path, root: &Path, format: IsolatedFormat)
        -> Result<Table, TableError>;
}
pub mod prescan { pub fn check(file: &mut File, format: IsolatedFormat) -> Result<(), TableError>; }
```

### `peroun-git`, `peroun-docs`, `peroun-winproc`

```rust
// peroun_git::hunks
pub enum RevertError { Moved, NewFile, Binary }
pub fn fingerprint(hunk: &Hunk) -> String;                   // hex SHA-256, P4-S2 E9's rule
pub fn revert_text(text: &str, hunk: &Hunk) -> Result<String, RevertError>;
// peroun_docs::layout
pub fn read_layout(file: File) -> Result<LayoutDeck, DeckError>;
pub fn read_media(file: File, part: &str, deck: &LayoutDeck) -> Result<Vec<u8>, DeckError>;
// peroun_docs::widgets
pub fn resolve(view: &serde_json::Value, state: Option<&serde_json::Value>,
    budget: &mut ImageBudget) -> Output;                    // Output::Widget { .. }
// peroun_docs::ansi
pub struct AnsiSpan { pub text: String, pub fg: Option<u8>, pub bg: Option<u8>, pub bold: bool,
    pub italic: bool, pub underline: bool }
pub fn spans(text: &str) -> Option<Vec<AnsiSpan>>;           // None: no SGR code in text
// peroun_winproc (Windows)
impl Job { pub fn limit_memory(&self, bytes: u64) -> io::Result<()>; }
pub mod thumbnail { pub fn shell_image(path: &Path, side: u32) -> io::Result<Vec<u8>>; } // PNG
```

`LayoutDeck`, `LayoutSlide`, `Shape` and the rest mirror the spec's `SlideLayoutDeck` types field
for field; `Output` gains `Widget { widget: Option<WidgetNode>, reason: Option<String> }`,
`Output::Text` gains `spans: Option<Vec<AnsiSpan>>` and `Output::Error` gains
`traceback_spans: Option<Vec<Vec<AnsiSpan>>>`, all `None` from P4-T21 until lane D.

`peroun_docs::notebook` gains `pub struct ImageBudget { pub left: usize }` (starting at
`MAX_NOTEBOOK_IMAGES`), which `read_notebook` already spends and `widgets::resolve` spends too.

### The host (`app/src-tauri`)

```rust
// viewer/mod.rs
pub const NOT_AVAILABLE: &str = "Not available yet";
pub fn reader_program() -> Option<PathBuf>;
// viewer/tables.rs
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
pub struct TableSource { pub path: PathBuf, pub root: PathBuf, pub format: TableFormat,
    pub delimiter: Option<char>, pub header: bool }
impl TableState {
    pub fn insert(&self, ops: Box<dyn TableOps>, source: Option<TableSource>) -> String;
    pub fn source_of(&self, table_id: &str) -> Option<TableSource>;
    pub fn filter(&self, table_id: &str, filter: Option<TableFilter>) -> Result<TableInfo, String>;
}
// viewer/isolated.rs (lane A)
pub struct ReaderSpec { pub program: PathBuf, pub limits_env: Option<String> }
pub struct ReaderPool { /* .. */ }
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
// viewer/query.rs (lane B)
pub struct QueryToolState { /* found path, chosen path, version, spreadsheet */ }
pub struct QueryDeps<'a> { pub tables: &'a TableState, pub tool: &'a QueryToolState,
    pub env: &'a [(String, String)], pub scratch: &'a Path, pub timeout: Duration }
pub fn tool_with(state: &QueryToolState, login_path: &OsStr, chosen: Option<&Path>) -> QueryTool;
pub fn query_with(deps: &QueryDeps<'_>, table_id: &str, sql: &str) -> Result<QueryOutcome, String>;
pub fn stop_with(deps: &QueryDeps<'_>, table_id: &str);
pub fn prelude(source: &TableSource, scratch: &Path, spreadsheet: bool)
    -> Result<String, &'static str>;
// viewer/hunks.rs (lane C)
pub fn hunk_revert_with(deps: &ConfigDeps<'_>, id: &str, cwd: &str, hunk: &HunkRef,
    base_hash: &str,
    diff: &dyn Fn(&str, &str) -> Result<peroun_git::FileDiff, String>)
    -> Result<RevertOutcome, String>;
// viewer/docs.rs (lane D)
pub fn slides_layout_with(state: &ViewerState, id: &str) -> Result<LayoutDeck, String>;
pub fn slides_media_with(state: &ViewerState, id: &str, part: &str) -> Result<Vec<u8>, String>;
// viewer/cmaps.rs (lane H); cmap_names.rs (real)
pub const CMAP_NAMES: &[&str];
pub fn cmap_with(read_asset: &dyn Fn(&str) -> Option<Vec<u8>>, name: &str)
    -> Result<Vec<u8>, String>;
// viewer/preview.rs (lane K)
pub fn system_preview_with(state: &ViewerState, pool: &ReaderPool, id: &str)
    -> Result<Vec<u8>, String>;
pub fn linux_previewer(run: &dyn Fn(&[&str]) -> Option<Output>) -> Option<PathBuf>;
pub fn quick_look_linux(gdbus: &Path, path: &Path, run: &dyn Fn(&Path, &[OsString]) -> io::Result<()>)
    -> Result<(), String>;
// viewer/dropped.rs (lane L)
pub fn open_dropped_with(state: &ViewerState, drops: &DropLog, paths: &[PathBuf], now: Instant)
    -> Result<DroppedOpen, String>;
```

`DropLog::claim` (Plan 3c) answers `AttachError::NotDropped`; `open_dropped_with` maps it to
"Drop the file again". `ConfigDeps`, `ViewerState`, `Granted` and `FileDiff` are the existing types,
unchanged.

### The UI

```ts
// viewer/openFile.ts (OpenFile gains)
sendToSession(sessionKey: string, text: string): void;
reviewSessions(path: string): ReviewSession[];
type ReviewSession = { key: string; title: string; agentName: string; cwd: string };
// viewer/types.ts (KindViewProps gains)
sendToSession?: (sessionKey: string, text: string) => void;
reviewSessions?: (path: string) => ReviewSession[];
// viewer/viewerApi.ts
export const viewerHunkRevert = (id: string, cwd: string, hunk: HunkRef, baseHash: string) =>
  invoke<RevertOutcome>("viewer_hunk_revert", { id, cwd, hunk, baseHash });
export const tableFilter = (tableId: string, filter: TableFilter | null) =>
  invoke<TableInfo>("table_filter", { tableId, filter });
export const tableQuery = (tableId: string, sql: string) =>
  invoke<QueryOutcome>("table_query", { tableId, sql });
export const tableQueryStop = (tableId: string) => invoke<void>("table_query_stop", { tableId });
export const queryTool = () => invoke<QueryTool>("query_tool");
export const queryToolPick = () => invoke<QueryTool>("query_tool_pick");
export const queryToolReset = () => invoke<QueryTool>("query_tool_reset");
export const slidesLayout = (id: string) => invoke<SlideLayoutDeck>("slides_layout", { id });
export const slidesMedia = (id: string, part: string) =>
  invoke<ArrayBuffer>("slides_media", { id, part });
export const viewerPdfCmap = (name: string) => invoke<ArrayBuffer>("viewer_pdf_cmap", { name });
export const viewerSystemPreview = (id: string) =>
  invoke<ArrayBuffer>("viewer_system_preview", { id });
// api.ts
export const viewerOpenDropped = (paths: string[]) =>
  invoke<DroppedOpen>("viewer_open_dropped", { paths });
// slots: props the lanes fill
type ReviewSlotProps = { file: ViewerFile; cwd: string | null; model: ChangeModel | null;
  lines: string[]; mode: "file" | "inline" | "side"; agentBusy: boolean; editing: boolean;
  sendToSession: OpenFile["sendToSession"]; reviewSessions: OpenFile["reviewSessions"];
  onReload: () => void;
  // the tab's close asks `ask` first when one is set
  guard: (ask: (() => Promise<boolean>) | null) => void };
type SlideViewSlotProps = { file: ViewerFile; deck: SlideLayoutDeck; visible: boolean };
type SqlBarSlotProps = { info: TableInfo; tool: QueryTool; onResult: (r: TableInfo | null) => void };
type SystemPreviewSlotProps = { file: ViewerFile; reason: "other" | "undecodable" };
type PaneDropProps = { paneId: string; onOpen: (files: ViewerFile[], paneId: string) => void };
```

Every limit of the spec's Limits table that the UI checks is in the `limits.ts` the table names,
and no lane restates a number.

## Tests

- `viewer_follow_up_limits_match_the_spec` (Rust) and `ui_follow_up_limits_match_the_spec`
  (UI): every Limits row against its constant, read from the spec's table.
- `follow_up_types_serialise_in_camel_case`: each new type's JSON keys.
- `reader_protocol_round_trips`: every `Op` and both `Answer` shapes through `write_answer` and
  `read_line`; a line of `max + 1` bytes is `TooLong`; a non-JSON line `NotJson`.
- `reader_program_is_found_next_to_the_app`: `PEROUN_READER` wins; else beside `current_exe`;
  else `None` with its line.
- `app_tree_has_no_parquet`: the xtask check on the app's tree.
- `follow_up_commands_are_registered`: each command of the spec's table answers through the mock
  runtime (the stubs' `NOT_AVAILABLE` or their empty value).
- `table_ops_serve_in_process_tables`: Plan 4's table commands through `TableOps` on a CSV and an
  `.xlsx` fixture answer as before.
- `cmap_names_match_the_copied_files`, `ansi_tokens_meet_contrast` (both themes, 4.5:1).
- `send_to_session_appends_and_focuses`: an empty draft gets the text; a draft with text gets a
  blank line then the text; the chat tab is focused (opened in the focused pane if hidden); nothing
  is sent (no `agentSend` call).
- `review_sessions_list_folder_sessions_first`: sessions in the folder or an ancestor, the tab's
  own first, then by activity; a session elsewhere is not listed.
- `follow_up_slots_are_lazy`, `follow_up_wrappers_invoke_their_commands`,
  `initial_code_calls_no_follow_up_wrapper` (only `viewerOpenDropped` is initial),
  `follow_up_tests_use_their_own_home`, `query_tool_setting_is_mounted`,
  `pane_drop_target_is_mounted`, `system_preview_slot_is_mounted`.
- Per-lane stub tests, deleted by their lanes: `lane_a_stubs_answer_not_available`
  (`crates/peroun-reader/tests/stubs_a.rs`), `lane_b_stubs_answer_not_available`
  (`crates/peroun-tables/tests/stubs_b.rs`, `app/src-tauri/tests/stubs_4b_b.rs`),
  `lane_c_stubs_answer_not_available`, `lane_d_stubs_answer_not_available`,
  `lane_k_stubs_answer_not_available`, `lane_l_stubs_answer_not_available`.

## Steps

- [ ] Apply P4-S2's rulings to the names and numbers here; the room move M1 named, if any, with
  initial JS before and after.
- [ ] Test author (blind): the tests above, from this file and the spec's Interfaces.
- [ ] Dependencies, the reader crate, notices; `cargo deny check` and `cargo xtask notices` green.
- [ ] Types, constants, stubs, registrations, routing; the reader's shipping and xtask order.
- [ ] UI wrappers, context, mounts, slots, placeholders, tokens, the map copy, budgets.
- [ ] `cargo xtask check` on macOS and under `cargo xtask linux`; the Windows-only parts on the
  hosted Windows runner; initial JS within this task's share.
- [ ] Commits `test(P4-T21): …` and `feat(P4-T21): …`; set this task `done`.
