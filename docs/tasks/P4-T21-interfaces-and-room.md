---
id: P4-T21
title: "Interfaces and room"
plan: plan-4b-viewers-follow-up
status: done
depends_on: [P4-S2]
test_commit: 5fdce424a4051dd35d6bf2e35f1382b78c78663c
feat_commit: 378460d0664dffe47c10d6f9bd5caf8ac9619f4a
---

# P4-T21: Interfaces and room

Lane 0, after P4-S2. Plan: `docs/plans/plan-4b-viewers-follow-up.md`; spec Interfaces, Limits and
Constraints. Every type, constant, fixed line, stub, command registration, slot, mount and budget
the lanes need, so the lanes start at once and never edit a shared file. P4-S2's rulings apply
first; where they changed a name or a number, this file and the spec say the new one.

## Files

- Create: `crates/peroun-reader-protocol/{Cargo.toml,src/lib.rs,src/limits.rs}` (real),
  `crates/peroun-reader/{Cargo.toml,src/lib.rs,src/main.rs,src/alloc.rs}` (real),
  `crates/peroun-reader/src/{serve,memory,open,thumbnail}.rs` (stubs),
  `crates/peroun-test-tools/{Cargo.toml,fakes/fake_query_tool.rs}` (the fake a stub that exits 1),
  `crates/peroun-tables/src/api.rs` (real),
  `crates/peroun-tables/src/{filter,memory_table,isolated}.rs` and
  `crates/peroun-tables/src/prescan/{mod,cfb,xls,xlsb,ods}.rs` (stubs),
  `crates/peroun-git/src/hunks.rs` (stub), `crates/peroun-docs/src/{layout,widgets}.rs` (stubs with
  their types), `crates/peroun-winproc/src/thumbnail.rs` (stub, `#[cfg(windows)]`),
  `app/src-tauri/src/viewer/{isolated,query,hunks,cmaps,preview,dropped}.rs` (stubs),
  `app/src-tauri/src/viewer/{limits,prefs,cmap_names}.rs` and `crates/peroun-docs/src/limits.rs`
  (real), `app/ui/src/viewer/review/{ReviewSlot.tsx,limits.ts}`,
  `app/ui/src/viewer/slides/{SlideViewSlot.tsx,limits.ts}`,
  `app/ui/src/viewer/table/{limits.ts,QueryToolSetting.tsx,sql/SqlBarSlot.tsx}`,
  `app/ui/src/viewer/html/limits.ts`, `app/ui/src/viewer/pdf/limits.ts`,
  `app/ui/src/viewer/system/SystemPreviewSlot.tsx`,
  `app/ui/src/workspace/drop/{PaneDrop.tsx,limits.ts}`, placeholder views
  `app/ui/src/viewer/review/ReviewParts.tsx`, `app/ui/src/viewer/slides/SlideView.tsx`,
  `app/ui/src/viewer/table/sql/SqlBar.tsx`, `app/ui/src/viewer/system/SystemPreview.tsx`,
  budgets `app/ui/lazy-chunks.d/{ReviewParts,SqlBar,SlideView,SystemPreview}.json`
- Modify: `app/src-tauri/src/changes.rs` (the hunk's `changes` field),
  `crates/peroun-tables/{Cargo.toml,src/lib.rs,src/model.rs}` and every `match` on `Format` in the
  crate (`open.rs`, `sheet.rs`), `crates/peroun-git/{Cargo.toml,src/lib.rs}`,
  `crates/peroun-docs/src/{lib.rs,ansi.rs,notebook.rs}` (the new output fields as empty values),
  `crates/peroun-winproc/{Cargo.toml,src/lib.rs,src/windows.rs}` (the three stubs
  `Job::limit_memory`, `Job::limit_active_processes` and `current_job_limits`, at the end of the
  file), `app/src-tauri/{Cargo.toml,tauri.release.conf.json,src/lib.rs}`,
  `app/src-tauri/src/viewer/{mod,tables,read,quicklook,docs}.rs` (routing, stubs called, the
  `quickLook` source, `TextContent.hash`), `app/src-tauri/src/attachments/{mod,store}.rs`
  (`DropLog::claim` made reachable from the viewer), `app/ui/src/{api.ts,App.css}`,
  `app/ui/src/viewer/{types,openFile,viewerApi,ViewerView}.ts(x)`,
  `app/ui/src/viewer/image/ImageView.tsx` (the preview slot in its undecodable state),
  `app/ui/src/workspace/{Workspace,Pane,SettingsView}.tsx`, `app/ui/vite.config.ts` (the map copy),
  `app/ui/lazy-chunks.d/{CodeView,TableView,HtmlView,PptxView,NotebookView,PdfView,ViewerView,SettingsView,ImageView}.json`
  (the grown budgets), `xtask/src/{check,bundle}.rs` (the reader and the fakes built before the
  tests; the two test invocations; the release check), `.github/workflows/{ci,release}.yml` (the
  reader per target, as P4-S2 E2 rules), `AGENTS.md` (the unsafe-code rows for
  `crates/peroun-winproc/src/thumbnail.rs` and `crates/peroun-reader/src/alloc.rs`),
  `docs/adr/0017-windows-process-control.md` (amended: COM through the `windows` crate for the
  shell's image factory), `Cargo.lock`,
  `THIRD_PARTY_NOTICES.md`, `typos.toml` (new words only). `app/src-tauri/src/settings.rs` is not
  changed.
- Tests: new `crates/peroun-reader-protocol/tests/protocol.rs`,
  `crates/peroun-reader/tests/stubs_a.rs`, `crates/peroun-tables/tests/stubs_b.rs`,
  `crates/peroun-docs/tests/stubs_d.rs`,
  `app/src-tauri/tests/{interfaces_4b,stubs_4b_b,stubs_4b_c,stubs_4b_k,stubs_4b_l}.rs`,
  `xtask/tests/gate_4b.rs`, `app/ui/tests/interfaces-4b/**`; the stub files are the lanes' (plan,
  Lanes)
- Changelog: none (no user-visible change)

## Behaviour

### Room

Measure initial JS after the mounts with the gate's own measure. P4-S2's M1 measured 0.11.0 at
173,408 B and this task's mounts at 251 B (the session links and their context) plus 94 B (a
minimal pane drop target), so the plan cap, 173,920 B, leaves P4-T36 about 260 B and no room move
is needed. If the measure is over 173,760 B, move `tabDrag.ts` into a lazy chunk with its budget.
Record the numbers in the commit message.

### The reader crates

- `peroun-reader-protocol` (library only): dependencies `serde`, `serde_json`, `base64` and
  `peroun-tables` with no features. `limits.rs`: every row of the spec's Limits table whose file
  it is, as a named constant, and `Limits::from_env(var: Option<&str>) -> Limits`, which takes
  smaller values only from a JSON object of whole numbers: `heap`, `addressSpace`, `line` and
  `previewBytes` in bytes; `start`, `open`, `page` and `long` in whole seconds; and `test`
  (a boolean, which turns on the test-only requests). A key it does not know, a value that is not
  a whole number, or a value larger than the default is ignored; zero counts as smaller.
  `READER_WINDOWS_ENV` (the variables the pool passes the reader on Windows, from P4-S2 E8;
  `["SystemRoot"]` until E8 rules, empty elsewhere). The reader's own lines
  `READER_ONE_FILE` ("This reader serves one file") and `TEST_ONLY` ("Not available"), real.
  `lib.rs`: `Request`,
  `Op`, `Answer`, `CellRef`, `ReaderEcho` and the codec for both directions, real and tested.
- `peroun-reader` (library and the binary `peroun-reader`): dependencies `peroun-reader-protocol`,
  `peroun-tables` (feature `reader`), `serde_json`, `base64`, `cap`; `nix` with `resource` on Unix
  and `process` on Linux; `peroun-winproc` on Windows. Workspace lints with the unsafe-code
  exception lints (as `peroun-winproc`); `unsafe` only in `alloc.rs`.
- `alloc.rs` (real, frozen): `Bounded`, a `Cap<System>` behind the reader's own `GlobalAlloc`.
  When the cap refuses an allocation it writes "reader: out of memory" to standard error and exits
  with `READER_OOM_EXIT` (86); an allocation made while ending goes straight to the system. Nothing
  in the reader aborts, so no crash report is written (P4-S2 E1).
- `main.rs`: `#[global_allocator] static ALLOC: Bounded = Bounded::new();` and
  `fn main() { std::process::exit(peroun_reader::serve::main(&ALLOC)) }`; anything but the single
  argument `--serve` exits 2.
- `serve::main` (stub) answers every request `{ "err": "Not available yet" }` until stdin closes.
- `peroun-test-tools` (`publish = false`, never shipped, no dependency but `serde_json`): the
  binary `fake-query-tool` at `fakes/fake_query_tool.rs`, outside `src/` so the sparse test trees
  hold it; P4-T21's stub prints "not written yet" and exits 1, and P4-T25's test author writes it.

### Shipping the reader, and the gate

As P4-S2's E2 rules, the reader ships as the helpers do: `app/src-tauri/tauri.release.conf.json`'s
`externalBin` gains `../../target/bundle-prep/peroun-reader`, beside `peroun-key` and
`peroun-mcp-env`; `cargo xtask bundle-prep` builds it in its own invocation
(`cargo build --locked -p peroun-reader --target <t> [--release]`) and stages
`peroun-reader-<triple>[.exe]`; the release workflow's portable Windows archive copies it as
`peroun-reader.exe`. `tauri.conf.json` gets no `externalBin` (there every `cargo build`, `clippy`
and test build of the app would fail without the file). `cargo xtask check` builds
`peroun-reader` and `fake-query-tool` (debug) before its test steps and sets `PEROUN_READER` to
`target/debug/peroun-reader[.exe]` and `PEROUN_FAKE_QUERY_TOOL` to the built fake; nothing is
copied into `app/src-tauri/binaries/`. The app's own cargo invocation never names the reader.
`xtask/src/bundle.rs` gains the release check `app_tree_has_no_parquet`:
`cargo tree -p peroun -e features --target <t>` holds no `parquet` package, no
`peroun-tables` feature `parquet` or `reader`, and no `peroun-reader` package.

The gate's `nextest` and coverage steps run twice so cargo's feature unification keeps the app's
tests free of Parquet: `cargo nextest run --workspace --exclude peroun-reader --locked`, then
`cargo nextest run -p peroun-reader -p peroun-tables --locked` (in which `peroun-tables` builds with
`reader` and `parquet`); coverage as `cargo llvm-cov nextest --no-report` for each, then one
`cargo llvm-cov report --json --summary-only`. Before running, the step lists each invocation's
tests (`cargo nextest list`) and fails when the first holds no `parquet_off` test or the second no
`parquet` test, so neither set is silently compiled out. `clippy` stays one workspace run.

`viewer::reader_program() -> Option<PathBuf>` (real, in `viewer/mod.rs`): `PEROUN_READER` when set
(tests), else `peroun-reader` (`.exe` on Windows) beside `std::env::current_exe()`, else `None`.

### Managed state (`lib.rs`)

`lib.rs` manages a `ReaderPool::new(ReaderSpec { program: reader_program(), limits_env: None },
..)` (a `None` program answers `READER_MISSING` on every open), a `QueryToolState` loaded from
`viewers.json`, and starts one thread that calls `ReaderPool::sweep_idle` every `READER_SWEEP`
(60 s) for the app's life. The `query_tool*` commands call `tool_with`, `pick_with` and
`reset_with` with the app's config folder, the owner's home and the core's file dialog.

### Viewer preferences (`viewer/prefs.rs`, real)

`ViewerPrefs { query_tool: Option<PathBuf> }`, stored as `{ "queryTool": "<path>" }` in
`<config dir>/viewers.json`: `load` answers the default for a missing, unreadable or over
`VIEWER_PREFS_MAX` file; `save` writes atomically (a temporary file in the folder, then a rename).
Only `pick_with` and `reset_with` call `save`. The owner's `settings.json` stays read-only.

### Types that grow

`TableFormat` gains `xls`; `TableInfo` gains `isolated`, `filtered` and `filtering`; `TableRows`
gains `numbers` (the file's row numbers of the rows sent); `Hunk` gains `changes`; the notebook
output types gain their spans and the `widget` kind; a slide table cell gains `rowSpan` (every
grid column has a cell; a covered one has `span` and `rowSpan` 0, P4-S2 E6); `ViewerFile` is
unchanged. `cap` is also a
dev-dependency of `peroun-tables`, for the pre-scan tests' counting allocator.

### Manifests the lanes need (written here, frozen after)

Every `Cargo.toml` is frozen after this task, so it adds what lanes A and C compile against. Each
package is already in `Cargo.lock` and on the allowlist; no new package enters the tree.

- `crates/peroun-git/Cargo.toml`: `serde = { version = "1", features = ["derive"] }` and
  `sha2 = "0.10"` (as `peroun-config` and `peroun-edit` have them); `serde_json = "1"` as a
  dev-dependency. `Change` and `ChangeRef` derive `Serialize` and `Deserialize` in camel case (the
  host's `Hunk` serializes `Change`; `ChangeRef` is an IPC argument); the fingerprint is `sha2`'s
  SHA-256 in lower-case hex. `peroun_git::{Hunk, DiffLine}` gain no derive: lane C's fixture test
  reads the host's JSON shape (P4-S2 E9) by hand through `serde_json::Value`, mapping `op` `" "`,
  `"-"` and `"+"` to the `char`.
- `crates/peroun-tables/Cargo.toml`: `bytes = { version = "1", optional = true }`, enabled by the
  `parquet` feature (`"dep:bytes"`), because lane A's positional `ChunkReader` names
  `bytes::Bytes` in `get_bytes` and parquet does not re-export it.
- `crates/peroun-winproc/Cargo.toml`: `serde = { version = "1", features = ["derive"] }` under
  `[target.'cfg(windows)'.dependencies]`, for `JobLimits`.

### `peroun-tables` (`api.rs` frozen, `lib.rs` lane B's after this task)

- `api.rs`, re-exported by `lib.rs`: `IsolatedFormat`, the filter types, `TablePage`,
  `PrescanLimits` (with `PrescanLimits::DEFAULT` from the constants), every `peroun-tables` row of
  the spec's Limits table, `FILTER_REFUSED`, `FILTER_TOO_MANY`, and
  `impl Table { #[cfg(feature = "reader")] pub fn open_isolated(..) }`, which calls
  `isolated::open` (lane A) and sets the table's `isolated` flag, so lane A never edits `lib.rs`.
- `model.rs`: `Format` gains `Xls`, `Xlsb` and `Ods` (mapped to `TableFormat` in
  `viewer/tables.rs`; Plan 4's `Format::Xlsx` path untouched), and `Format`, `ColumnType`,
  `Column` and `Info` derive `Serialize` and `Deserialize` in camel case (`serde` becomes a plain
  dependency; it is in every tree already). `Info` gains `isolated`, `filtered` and `filtering`.
- `lib.rs`: `Reader` gains `Memory(MemoryTable)` (the stub serves no rows), `Table` gains its
  `isolated` field, `row_numbers` (real for Plan 4's tables: the plain offsets, or the sort
  order's file rows when sorted; lane B adds the filter), and the stubs `filter`,
  `filter_with_limit` and `from_rows` (an empty table).
- Features: `parquet` as before; `reader = ["parquet"]` gates `open_isolated`, `isolated` and
  `prescan`. Only `peroun-reader` enables `reader`.

### Table routing (`viewer/tables.rs`, real)

`TableOps` with an implementation for `peroun_tables::Table` that calls its methods as Plan 4's
commands did (`rows` answers `Table::rows` with `Table::row_numbers`), so every Plan 4 table test
passes unchanged; `rows_with` fills `TableRows.numbers` from it. `CellRef` becomes
`pub use peroun_reader_protocol::CellRef` (the same JSON). `TableState` holds
`Box<dyn TableOps>` per table id and a `TableSource` per table (the granted path, its root and the
format) for SQL; `source_of` answers the delimiter and header from the table's current `Info`
(after any `set_header`), not the values stored at insert; `insert_result(source_id, ops)` closes
the source's previous result before it inserts the new one, `close_result(source_id)` closes it,
Plan 4's `table_close` on a result id does the same (Back to the file calls it), and the
least-recently-used eviction skips a table with a live result. `table_filter` calls
`TableOps::filter`; `table_open` calls `isolated::open_isolated` (lane A's stub answers "not
supported") when the id's kind is `table` and its format is isolated, which until lane A never
happens (kind detection gives `other`).

### `quickLook` (`viewer/read.rs`, `viewer/quicklook.rs`)

`quicklook.rs` gains, on Linux only, `start_linux_check(login_path: OsString)` and
`linux_gdbus() -> Option<&'static Path>`. The check never runs on the read path: `lib.rs` setup
starts one thread that takes the login shell's PATH with the call `lib.rs` already makes for the
agent (`peroun_paths::with_login_shell(Env::current(), LOGIN_PATH_TIMEOUT)`, its `PATH` joined)
and calls `start_linux_check`, which, only when `DBUS_SESSION_BUS_ADDRESS` is set (else `gdbus`
would start a bus; P4-S2 E8) and otherwise storing `None`, runs
`preview::linux_previewer(login_path, run)` once, with a
`run` that starts the given program with the given arguments and waits at most 5 s, and stores the
answer in a `OnceLock`. `linux_gdbus()` answers the stored value, `None` until the check is done,
so `file_facts` never waits and a test process that never builds the app starts no login shell.
`read.rs` sets
`quick_look: quicklook::available()`: `true` on macOS (as before), on Linux
`linux_gdbus().is_some()` (lane K's stub answers `None`), `false` elsewhere. On Linux
`preview_command(path)` answers `linux_gdbus()` and then `preview::linux_command(gdbus, path)`
(lane K's stub answers `None`), so `viewer_quick_look` keeps Plan 4's `quick_look_with` and its
one-at-a-time `QuickLookState`, and its `ONLY_MACOS` line stays for a system with no previewer.

### Windows dependencies, unsafe code and the probe

Before this task writes any manifest, P4-S2's E8 has its result from the hosted Windows runner
(through a `ci/` branch, as P8-S1 did). Unless E8 rules otherwise, `peroun-winproc` gains the
`windows` crate 0.62 (`Win32_Foundation`, `Win32_UI_Shell`, `Win32_System_Com`,
`Win32_Graphics_Gdi`, `Win32_Storage_FileSystem`) and `png` 0.18, Windows only; `AGENTS.md`'s
unsafe-code table gains `crates/peroun-winproc/src/thumbnail.rs` ("the shell's image factory, a
COM interface no allowlisted crate wraps safely"), and ADR 0017 gains a section for it. `windows.rs`
gains, at the end of the file, `Job::limit_memory` and `Job::limit_active_processes`, each a stub
answering `Ok(())`, and `current_job_limits()` (the limits of the job the calling process is in,
through `IsProcessInJob` first, both `None` when the process is in no job, then
`QueryInformationJobObject` with a null handle; stub `Ok(JobLimits::default())`); their bodies are
lane A's one hunk. `JobLimits` derives `Default`, `Serialize` and `Deserialize` (camel case), and
`testEcho`'s `limits` on Windows is `serde_json::to_string(&JobLimits)`.

### Stubs

Each answers `NOT_AVAILABLE` ("Not available yet") or the empty value named here, until its lane:
`isolated::{open_isolated, ReaderPool::*}` (A; `open` answers `READER_MISSING` when the spec has
no program, else not available), `peroun_tables::isolated::open` (A, `Unsupported`),
`query::{query_with, stop_with, tool_with, pick_with, reset_with}` (B, the tool answers
`found: false`), `Table::filter` and `filter_with_limit` (`Unsupported`), `Table::from_rows` (an
empty table), `filter::apply`, the pre-scans (pass), `hunks::change_revert_with` (C),
`peroun_git::hunks::{changes, revert_text}` (an empty list; `Err(Moved)`),
`layout::read_layout` (`Err(Unreadable)`), `docs::{slides_layout_with, slides_media_with}` (D),
`widgets::resolve` (every widget `shown: false`, reason "Not available yet"), `ansi::spans` (`None`),
`cmaps::cmap_with` (H), `preview::{system_preview_with, linux_previewer, linux_command}` (K;
`linux_previewer` and `linux_command` answer `None`), `thumbnail::answer` (K, the no-preview line),
`dropped::open_dropped_with` (L), `Job::limit_memory`, `Job::limit_active_processes` and
`current_job_limits` (A,
`Ok(())` doing nothing).

### Fixed lines and host limits (`app/src-tauri/src/viewer/limits.rs`, real)

Every row of the spec's Limits table whose file it is (`VIEWER_PREFS_MAX` included),
`QUERY_TOOL_FLOOR` (P4-S2, E3), `QUERY_SENTINEL` (`peroun-locked`), `DROP_OPEN_MAX` (mirroring the
UI's), and the fixed lines: `READER_FAILED` ("This file is too large or too damaged
to read here"), `READER_EVICTED` ("Closed to make room; Reload"), `READER_MISSING` ("This file needs
Peroun's reader, which is missing; reinstall Peroun"), `QUERY_NO_TOOL` ("No query tool found"),
`QUERY_TOO_OLD` ("This query tool is too old for safe use here"), `QUERY_NO_READER` ("Your query
tool has no reader for this format here"), `QUERY_BAD_PATH` ("This file's path cannot be passed to
the query tool"), `QUERY_DOT_LINE` ("Lines starting with a dot are not run here"), `QUERY_TOO_MUCH`
("The query tool's answer is too long; add a LIMIT"), `QUERY_NOT_LOCKED` ("Your query tool did not
confirm its locked settings; nothing was shown"),
`QUERY_TIMED_OUT` ("The query took longer
than 60 s and was stopped"), `QUERY_BUSY_TABLE` ("A query is already running for this table"),
`QUERY_BUSY` ("Two queries are running; wait for one"), `REVERT_NEW_FILE` ("A new file cannot be
rejected here"), `REVERT_OUTSIDE` ("This file is not in a repository Peroun knows"), `DROP_AGAIN`
("Drop the file again"), `PREVIEW_NONE` ("The system has no preview for this file"),
`PREVIEW_FAILED` ("The previewer could not open this file"), `CMAP_UNKNOWN` ("Unknown character
map"), `CMAP_UNREADABLE` ("The character map could not be read"). `peroun-tables`' `api.rs` holds
`FILTER_REFUSED` ("This filter cannot be used") and `FILTER_TOO_MANY` ("Too many rows to filter").
The UI's lines (Section 1's
"Wait for the agent's turn to end" and the rest) live in the `limits.ts` of their view.

### Fingerprints and the close guard

- The whole-file diff is one git hunk, so a change is one run of it (Plan 4's `runs()` rule in
  `viewer/code/changes/model.ts`). The host's `Hunk` (`app/src-tauri/src/changes.rs`) gains
  `changes: Vec<Change>`, filled from `peroun_git::hunks::changes` (lane C's stub answers an empty
  list until then) wherever the host builds hunks (`git_file_diff`, `git_file_diff_full`);
  `api.ts`'s `Hunk` gains `changes: Change[]` with
  `type Change = { index: number; oldStart: number; newStart: number; removed: number;
  added: number; fingerprint: string }`, and `ChangeRef` is the spec's.
- `ReviewSlotProps.guard` registers a check the viewer tab's close awaits, wired into the
  workspace's close path beside Plan 5's unsaved-text check.
- The Reject's base hash: `TextContent` (`viewer/read.rs`, `api.ts`) gains `hash: string`, filled
  in `read_text_as` with `peroun_edit::text::hash_hex` of the bytes read, the same function and
  bytes `editor_open` uses for `EditBase.hash`, so the view sends the hash of the text it shows,
  never the disk's at Reject time. `ReviewSlotProps` gains `baseHash: string | null` (the
  `TextContent.hash` of the text shown; `null` before the first read) and `ends: "lf" | "crlf"`
  (from `TextContent.crlf`), and `CodeView` passes both. A read-only file needs no UI reason: the
  core answers `refused` with the editor's fixed line (P4-T27 step 1), and the UI shows it.

### UI

- `api.ts` gains only `viewerOpenDropped` (the pane drop calls it from initial code); every other
  new wrapper lives in `viewer/viewerApi.ts`: `viewerChangeRevert`, `tableFilter`, `tableQuery`,
  `tableQueryStop`, `queryTool`, `queryToolPick`, `queryToolReset`, `slidesLayout`, `slidesMedia`,
  `viewerPdfCmap`, `viewerSystemPreview`.
- `openFile.ts`: `SessionLinks` and `SessionLinksContext` (Interfaces; `OpenFile` is unchanged,
  P4-S2 M1), provided by `Workspace.tsx` beside `OpenFileContext` per tab, real there:
  `sendToSession` appends with a blank line to the draft through `sessionStore.setDraft`, focuses
  the session's chat tab (opening it in the focused pane if no tab shows it) and sets
  `composerFocus`; `reviewSessions` lists live sessions whose canonical `cwd` is the path's folder
  or an ancestor, the tab's `cwd` first, then by last activity. Whether a turn runs in the file's
  folder is the existing `ViewerTabProps.agentBusy`, which the workspace already passes every
  viewer tab from its busy folders; nothing new computes it.
- `ViewerView.tsx` mounts `SystemPreviewSlot` in the `other` branch, and `ImageView.tsx` mounts it
  (`reason: "undecodable"`) in its broken-image state (`failed`); `ViewerView.tsx` reads
  `SessionLinksContext` and passes `sendToSession`, `reviewSessions` and its `agentBusy` prop to
  `CodeView`.
  `Pane.tsx` mounts `PaneDropTarget` (stub: renders nothing). `SettingsView.tsx` gains a
  "Viewers" section mounting `QueryToolSetting` (placeholder: "Query tool").
- `App.css`: 16 `--ansi-*` tokens per theme, starting from the terminal tab's 16 colours (the
  terminal library's defaults, as `theme.ts` sets only background, foreground, cursor and
  selection), each 4.5:1 on
  `--surface` in both themes (a token that fails is darkened or lightened and the change noted).
- `vite.config.ts` copies `node_modules/pdfjs-dist/cmaps/*.bcmap` and its licence into
  `assets/pdf-cmaps/`; `cmap_names.rs` lists the names as file stems (`UniJIS-UCS2-H`), written
  from the folder by a script in xtask (`cargo xtask cmaps`), checked by
  `cmap_names_match_the_copied_files`. The 168 packed maps add about 0.95 MB to the app
  (P4-S2 M2).
- Budgets: `ReviewParts` 6, `SqlBar` 3, `SlideView` 8, `SystemPreview` 3; grown `CodeView` 18,
  `TableView` 13, `HtmlView` 6, `PptxView` 5, `NotebookView` 10, `PdfView` 11, `ViewerView` 7,
  `SettingsView` 4, `ImageView` 5 (KiB gzip), or the figures P4-S2's M1 rules.
- `THIRD_PARTY_NOTICES.md`: `cap`, `png`, the `windows` crate, the Parquet crates the reader ships,
  and the character maps (BSD-3-Clause), with `cargo xtask notices` green.

## Interfaces

The spec's Shared types (TypeScript) are binding; Rust mirrors them in snake case with
`serde(rename_all = "camelCase")`. Every lane copies the signatures it uses verbatim.

### `peroun-reader-protocol` and `peroun-reader`

```rust
// peroun_reader_protocol (lib.rs, limits.rs)
pub struct Limits { pub heap: usize, pub address_space: u64, pub start: Duration,
    pub open: Duration, pub page: Duration, pub long: Duration, pub line: usize,
    pub preview_bytes: usize, pub test: bool }
impl Limits { pub fn default() -> Limits; pub fn from_env(var: Option<&str>) -> Limits; }
pub const READER_WINDOWS_ENV: &[&str];   // P4-S2 E8's set on Windows, `&[]` elsewhere
#[serde(rename_all = "camelCase")]
pub struct CellRef { pub row: u64, pub column: u32 }
#[serde(tag = "op", rename_all = "camelCase")]
pub enum Op { Open { path: PathBuf, root: PathBuf, format: IsolatedFormat }, Info,
    SelectSheet { sheet: u32 }, SetHeader { header: bool }, Rows { offset: u64, limit: u32 },
    Sort { column: Option<u32>, descending: bool },
    Find { query: String, from: Option<CellRef>, backwards: bool },
    Filter { filter: Option<TableFilter> },
    Thumbnail { path: PathBuf, root: PathBuf, side: u32 }, Close,
    // answered only when `Limits::test`; otherwise "Not available"
    TestAllocate { bytes: u64 }, TestCrash, TestHang, TestSlowRows { seconds: u32 }, TestEcho,
    TestOpen { path: PathBuf } }
pub struct Request { pub id: u64, #[serde(flatten)] pub op: Op }
pub enum Answer { Ok { id: u64, ok: serde_json::Value }, Err { id: u64, err: String } }
pub struct ReaderEcho { pub env: Vec<(String, String)>, pub args: Vec<String>, pub cwd: PathBuf,
    pub limits: String }  // `testEcho`; Windows: `serde_json::to_string(&JobLimits)`
pub enum LineError { TooLong, NotJson, Io }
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
    pub fn seal() -> io::Result<()>; }             // after the first open; Unix only does work
pub mod thumbnail { pub fn answer(path: &Path, root: &Path, side: u32, max_bytes: usize)
    -> Result<Vec<u8>, String>; }
pub mod open { pub fn check(path: &Path, root: &Path) -> Result<File, String>;
    pub fn open(path: &Path, root: &Path, format: IsolatedFormat) -> Result<Table, String>; }
```

`ok` by request is the spec's table (Interfaces, The reader's protocol): `peroun_tables::Info`,
`TablePage`, `Option<CellRef>`, `{ "png": <base64> }`, `{}`, `ReaderEcho` for `testEcho`,
`{ "opened": bool, "error": string | null }` for `testOpen`.

### `peroun-tables`

```rust
// api.rs (frozen), re-exported by lib.rs
pub enum IsolatedFormat { Parquet, Xls, Xlsb, Ods }       // serde lower case
pub enum FilterOp { Contains, NotContains, Equals, NotEquals, StartsWith, Empty, NotEmpty,
    Eq, Ne, Lt, Le, Gt, Ge, Between }
pub struct ColumnCondition { pub column: usize, pub op: FilterOp, pub value: Option<String>,
    pub value2: Option<String> }
pub struct TableFilter { pub any: Option<String>, pub columns: Vec<ColumnCondition> }
pub struct TablePage { pub rows: Vec<Row>, pub numbers: Vec<u64> }
pub struct PrescanLimits { pub cfb_sectors: u64, pub cfb_stream: u64, pub biff_records: u64,
    pub sheet_cells: u64, pub shared_strings: u64, pub ods_row_repeat: u64,
    pub ods_col_repeat: u64 }
impl PrescanLimits { pub const DEFAULT: PrescanLimits; }
pub const FILTERS_MAX: usize = 16; pub const FILTER_VALUE_MAX: usize = 1024;
pub const FILTER_MAX_ROWS: u64 = SORT_MAX_ROWS;
// and CFB_MAX_SECTORS, CFB_MAX_STREAM, BIFF_MAX_RECORDS, ODS_MAX_ROW_REPEAT, ODS_MAX_COL_REPEAT,
// FILTER_REFUSED ("This filter cannot be used"), FILTER_TOO_MANY ("Too many rows to filter")
impl Table {
    #[cfg(feature = "reader")]
    pub fn open_isolated(path: &Path, root: &Path, format: IsolatedFormat)
        -> Result<Table, TableError>;
}
// lib.rs (lane B's after this task)
impl Table {
    pub fn filter(&mut self, filter: Option<TableFilter>) -> Result<(), TableError>;
    #[doc(hidden)]
    pub fn filter_with_limit(&mut self, filter: Option<TableFilter>, max_rows: u64)
        -> Result<(), TableError>;
    pub fn row_numbers(&mut self, offset: u64, limit: usize) -> Result<Vec<u64>, TableError>;
    pub fn from_rows(columns: Vec<Column>, rows: Vec<Row>, note: Option<String>) -> Table;
}
// prescan/mod.rs (lane A's), with the `reader` feature
pub mod prescan {
    pub fn check(file: &mut File, format: IsolatedFormat) -> Result<(), TableError>;
    #[doc(hidden)]
    pub fn check_with_limits(file: &mut File, format: IsolatedFormat, limits: &PrescanLimits)
        -> Result<(), TableError>;
}
// isolated.rs (lane A's)
pub(crate) fn open(path: &Path, root: &Path, format: IsolatedFormat) -> Result<Table, TableError>;
```

`Format`, `ColumnType`, `Column`, `Info`, the filter types, `TablePage` and `IsolatedFormat`
derive `Serialize` and `Deserialize` with `rename_all = "camelCase"`; `Row` stays
`Vec<Option<String>>`.

### `peroun-git`, `peroun-docs`, `peroun-winproc`

```rust
// peroun_git::hunks; Change and ChangeRef derive Serialize and Deserialize, camel case
pub enum RevertError { Moved, NewFile, Binary }
pub struct Change { pub index: u32, pub old_start: u32, pub new_start: u32, pub removed: u32,
    pub added: u32, pub fingerprint: String }               // one run of a hunk; hex SHA-256
pub struct ChangeRef { pub old_start: u32, pub new_start: u32, pub fingerprint: String }
pub fn changes(hunk: &Hunk) -> Vec<Change>;                 // `runs()`'s rule, P4-S2 E9's
pub fn revert_text(text: &str, hunk: &Hunk, change: &ChangeRef) -> Result<String, RevertError>;
// peroun_docs::layout
pub fn read_layout(file: File) -> Result<LayoutDeck, DeckError>;
pub fn read_media(file: File, part: &str, deck: &LayoutDeck) -> Result<Vec<u8>, DeckError>;
// peroun_docs::limits (real): the 16 standard colours as `xterm` defines them, one table for both
// themes, used only to map 256-colour and true-colour codes to an index 0-15
pub const ANSI_RGB: [[u8; 3]; 16] = [[0, 0, 0], [205, 0, 0], [0, 205, 0], [205, 205, 0],
    [0, 0, 238], [205, 0, 205], [0, 205, 205], [229, 229, 229], [127, 127, 127], [255, 0, 0],
    [0, 255, 0], [255, 255, 0], [92, 92, 255], [255, 0, 255], [0, 255, 255], [255, 255, 255]];
// peroun_docs::widgets
pub fn resolve(view: &serde_json::Value, state: Option<&serde_json::Value>,
    budget: &mut ImageBudget) -> Output;                    // Output::Widget { .. }
// peroun_docs::ansi
pub struct AnsiSpan { pub text: String, pub fg: Option<u8>, pub bg: Option<u8>, pub bold: bool,
    pub italic: bool, pub underline: bool }
pub fn spans(text: &str) -> Option<Vec<AnsiSpan>>;           // None: no SGR code in text
// peroun_winproc (Windows)
impl Job { pub fn limit_memory(&self, bytes: u64) -> io::Result<()>;
    pub fn limit_active_processes(&self, count: u32) -> io::Result<()>; }
pub struct JobLimits { pub process_memory: Option<u64>, pub active_processes: Option<u32> }
pub fn current_job_limits() -> io::Result<JobLimits>;  // the caller's job; in none: both None
pub mod thumbnail { pub fn shell_image(path: &Path, side: u32) -> io::Result<Vec<u8>>; // PNG
    pub fn is_cloud_placeholder(attributes: u32) -> bool; }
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
pub struct TableSource { pub path: PathBuf, pub root: PathBuf, pub format: TableFormat,
    pub delimiter: Option<char>, pub header: bool }
impl TableState {
    pub fn insert(&self, ops: Box<dyn TableOps>, source: Option<TableSource>) -> String;
    pub fn source_of(&self, table_id: &str) -> Option<TableSource>;
    pub fn filter(&self, table_id: &str, filter: Option<TableFilter>) -> Result<TableInfo, String>;
    pub fn insert_result(&self, source_id: &str, ops: Box<dyn TableOps>) -> Result<String, String>;
    pub fn close_result(&self, source_id: &str);
}
// viewer/quicklook.rs
pub fn available() -> bool;
#[cfg(target_os = "linux")] pub fn start_linux_check(login_path: OsString);  // lib.rs setup
#[cfg(target_os = "linux")] pub fn linux_gdbus() -> Option<&'static Path>;   // None until done
pub fn preview_command(path: &Path) -> Option<(PathBuf, Vec<OsString>)>;     // Linux: lane K's
// viewer/prefs.rs
pub struct ViewerPrefs { pub query_tool: Option<PathBuf> }
pub fn load(config_dir: &Path) -> ViewerPrefs;
pub fn save(config_dir: &Path, prefs: &ViewerPrefs) -> io::Result<()>;
// viewer/isolated.rs (lane A)
pub struct ReaderSpec { pub program: Option<PathBuf>, pub limits_env: Option<String> }
// The pool's own waits are `Limits::from_env(spec.limits_env.as_deref())`'s start, open, page
// and long (smaller only), so a test sets `{"test": true, "page": 2}`.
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
pub fn tool_with(state: &QueryToolState, login_path: &OsStr, chosen: Option<&Path>, home: &Path)
    -> QueryTool;
pub fn pick_with(state: &QueryToolState, config_dir: &Path, login_path: &OsStr, home: &Path,
    pick: &dyn Fn() -> Option<PathBuf>) -> QueryTool;      // stores the canonical pick
pub fn reset_with(state: &QueryToolState, config_dir: &Path, login_path: &OsStr, home: &Path)
    -> QueryTool;                                          // clears it
pub fn quote(value: &str) -> Result<String, &'static str>; // 'value' with ' doubled; QUERY_BAD_PATH
pub fn query_with(deps: &QueryDeps<'_>, table_id: &str, sql: &str) -> Result<QueryOutcome, String>;
pub fn stop_with(deps: &QueryDeps<'_>, table_id: &str);
pub fn prelude(source: &TableSource, scratch: &Path, spreadsheet: bool)
    -> Result<String, &'static str>;
// viewer/hunks.rs (lane C)
pub fn change_revert_with(deps: &ConfigDeps<'_>, id: &str, cwd: &str, change: &ChangeRef,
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
pub fn linux_previewer(login_path: &OsStr, run: &dyn Fn(&Path, &[&str]) -> Option<Output>)
    -> Option<PathBuf>;                                    // the `gdbus` path
pub fn linux_command(gdbus: &Path, path: &Path) -> Option<(PathBuf, Vec<OsString>)>;
// viewer/dropped.rs (lane L)
pub fn open_dropped_with(state: &ViewerState, drops: &DropLog, paths: &[PathBuf], now: Instant)
    -> Result<DroppedOpen, String>;
```

`DropLog::claim` (Plan 3c) answers `AttachError::NotDropped`; `open_dropped_with` maps it to
"Drop the file again". `ConfigDeps`, `ViewerState`, `Granted` and `FileDiff` are the existing types,
unchanged.

### The UI

```ts
// viewer/openFile.ts (OpenFile is unchanged)
type SessionLinks = { sendToSession(sessionKey: string, text: string): void;
  reviewSessions(path: string): ReviewSession[] };
export const SessionLinksContext: React.Context<SessionLinks | null>;
type ReviewSession = { key: string; title: string; agentName: string; cwd: string };
// viewer/types.ts (KindViewProps gains)
sendToSession?: (sessionKey: string, text: string) => void;
reviewSessions?: (path: string) => ReviewSession[];
// viewer/viewerApi.ts
export const viewerChangeRevert = (id: string, cwd: string, change: ChangeRef, baseHash: string) =>
  invoke<RevertOutcome>("viewer_change_revert", { id, cwd, change, baseHash });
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
// api.ts: TextContent gains `hash: string` (hex SHA-256 of the bytes read, as EditBase.hash)
type ReviewSlotProps = { file: ViewerFile; cwd: string | null; model: ChangeModel | null;
  lines: string[]; mode: "file" | "inline" | "side"; agentBusy: boolean; editing: boolean;
  baseHash: string | null; ends: "lf" | "crlf";
  sendToSession: SessionLinks["sendToSession"]; reviewSessions: SessionLinks["reviewSessions"];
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
- `reader_protocol_round_trips` (`crates/peroun-reader-protocol/tests/protocol.rs`): every `Op`
  through `write_request` and `read_request`, and both `Answer` shapes with each `ok` value of the
  spec's table (`Info`, `TablePage`, `Option<CellRef>`, `{ png }`, `{}`, `ReaderEcho`) through
  `write_answer` and `read_answer`; a line of `max` bytes is read, `max + 1` is `TooLong`; a
  non-JSON line `NotJson`; `Limits::from_env` takes smaller values only.
- `reader_program_is_found_next_to_the_app`: `PEROUN_READER` wins; else beside `current_exe`;
  else `None` with its line.
- `app_tree_has_no_parquet` (`xtask/tests/gate_4b.rs`): the xtask check on the app's tree, which
  also fails on a synthetic tree listing `peroun-reader`.
- `gate_runs_parquet_off_and_parquet_tests` (`xtask/tests/gate_4b.rs`): the gate's two test
  invocations, read from the step's argument lists, exclude and then select `peroun-reader`, and
  the marker check fails on a test list without `parquet_off` or without `parquet`.
- `results_never_evict_their_source`: with `MAX_OPEN_TABLES` tables open and one holding a result,
  opening one more evicts another table, never that one; `insert_result` twice for one source
  leaves one result; `close_result` closes it.
- `viewer_prefs_round_trip`: `save` then `load` in a temporary folder; a missing, broken or
  over-`VIEWER_PREFS_MAX` file loads the default; `save` leaves no temporary file.
- `reader_pool_is_managed`: the built app state holds a pool and a query tool state; a pool whose
  spec has no program answers `READER_MISSING`.
- `quick_look_follows_the_previewer` (`#[cfg(target_os = "macos")]`): `available()` is `true`.
  Its Linux row lives in lane K's `stubs_4b_k.rs` (`available()` is `false` with the stub), which
  lane K deletes and replaces with P4-T35's own tests.
- `follow_up_commands_are_registered`: each command of the spec's table is registered: through the
  mock runtime it answers something other than the runtime's unknown-command error (the answer
  itself is not checked, so lanes filling their commands keep it green).
- `table_ops_serve_in_process_tables`: Plan 4's table commands through `TableOps` on a CSV and an
  `.xlsx` fixture answer as before.
- `cmap_names_match_the_copied_files`, `ansi_tokens_meet_contrast` (both themes, 4.5:1).
- `send_to_session_appends_and_focuses`: an empty draft gets the text; a draft with text gets a
  blank line then the text; the chat tab is focused (opened in the focused pane if hidden); nothing
  is sent (no `agentSend` call).
- `review_sessions_list_folder_sessions_first`: sessions in the folder or an ancestor, the tab's
  own first, then by activity; a session elsewhere is not listed.
- `viewer_text_hash_matches_the_editor`: on a CRLF file and a UTF-16 file, `viewer_text`'s
  `hash` equals `editor_open`'s `base.hash`.
- `table_source_follows_the_header`: `source_of` after `set_header(false)` answers
  `header: false`.
- `session_links_are_provided_per_tab`: a viewer tab reads `SessionLinksContext` from the
  workspace, and existing tests that pass `vi.fn()` as an `OpenFile` still type-check.
- `code_view_gets_the_tab_agent_busy`: `ViewerView` passes its `agentBusy` prop to `CodeView`
  unchanged.
- `bounded_counts_allocations` (`crates/peroun-reader`, unit): `allocated` grows and shrinks with
  a vector, and `set_limit` below it is refused; the exit on a refused allocation is P4-T22's
  test, through the real `serve`.
- `follow_up_slots_are_lazy`, `follow_up_wrappers_invoke_their_commands`,
  `initial_code_calls_no_follow_up_wrapper` (only `viewerOpenDropped` is initial),
  `follow_up_tests_use_their_own_home`, `query_tool_setting_is_mounted`,
  `pane_drop_target_is_mounted`, `system_preview_slot_is_mounted`.
- Per-lane stub tests, deleted by their lanes: `lane_a_stubs_answer_not_available`
  (`crates/peroun-reader/tests/stubs_a.rs`), `lane_b_stubs_answer_not_available`
  (`crates/peroun-tables/tests/stubs_b.rs`, `app/src-tauri/tests/stubs_4b_b.rs`),
  `lane_c_stubs_answer_not_available`, `lane_d_stubs_answer_not_available`,
  `lane_k_stubs_answer_not_available` (with the Linux `available()` row),
  `lane_l_stubs_answer_not_available`.

## Steps

- [ ] Apply P4-S2's rulings to the names and numbers here; the room move M1 named, if any, with
  initial JS before and after.
- [ ] Test author (blind): the tests above, from this file and the spec's Interfaces.
- [ ] P4-S2's E8 result from the hosted Windows runner is in the spike before any manifest is
  written; the Windows dependencies follow it.
- [ ] Dependencies, the three new crates, notices, the unsafe-code row and ADR 0017's amendment;
  `cargo deny check` and `cargo xtask notices` green.
- [ ] Types, constants, stubs, registrations, routing, managed state, prefs; the reader's
  shipping, the xtask order and the two test invocations.
- [ ] UI wrappers, context, mounts, slots, placeholders, tokens, the map copy, budgets.
- [ ] `cargo xtask check` on macOS and under `cargo xtask linux`; the Windows-only parts on the
  hosted Windows runner; initial JS within this task's share.
- [ ] Commits `test(P4-T21): …` and `feat(P4-T21): …`; set this task `done`.
