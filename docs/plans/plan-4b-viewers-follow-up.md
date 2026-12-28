# Viewers Follow-up Implementation Plan (Plan 4b)

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development to
> implement this plan task by task, with the blind-test protocol. Each task's status and its full
> detail live in `docs/tasks/<id>-<slug>.md`; this plan carries the rules shared by all of them.

**Goal:** finish what Plan 4 left: comments on the code viewer's lines sent to a session's message
box, each change accepted or rejected; filters on every table and SQL through the owner's
installed query tool; Parquet, `.xls`, `.xlsb` and `.ods` read in a separate reader process with a
memory cap, behind Peroun's own pre-scans; HTML with the files beside it; slides drawn with their
layout; notebook widgets from saved state and coloured tracebacks; PDF outlines and character
maps; a system preview on Windows and Linux; files dropped on a pane opened. Release 0.13.0.

**Architecture:** a new program, `peroun-reader` (its own crate, shipped as the bundler's external
binary), reads the hostile table formats behind a counting allocator and the system's memory
limits, and on Windows draws the shell's still previews; its protocol and limits live in
`peroun-reader-protocol`, the only reader crate the app links, so the app never turns Parquet on;
the host's `viewer/tables.rs` serves in-process and isolated tables through one `TableOps` trait.
`peroun-tables` gains filters,
result tables and the pre-scans; `peroun-git` gains changes (the runs of a hunk) with fingerprints
and the reject text, saved through Plan 5's `editor_save_routed`; `peroun-docs` gains the slide
layout model, widget state and ANSI spans. The UI adds a review layer to the code viewer, a filter
row and a SQL bar to the grid, a slide view, widget and colour rendering in notebooks, inlined HTML
files, a PDF outline panel and map reader, the Windows preview and a pane drop target.

**Tech stack:** as before; new crates `peroun-reader` (the program), `peroun-reader-protocol` and
`peroun-test-tools` (test programs, never shipped); `cap` the only new dependency; new features of
`nix`; the `windows` and `png` crates (already in the lock) for `peroun-winproc` on Windows; `serde`
in `peroun-tables`; nothing new in the UI or the sidecar.

**Spec:** `docs/specs/2026-12-31-viewers-follow-up.md` (decided under the owner's delegation, with
its [Decisions](../specs/2026-12-31-viewers-follow-up.md#decisions),
[Limits](../specs/2026-12-31-viewers-follow-up.md#limits) and
[Not in this plan](../specs/2026-12-31-viewers-follow-up.md#not-in-this-plan)). Parent:
`docs/specs/2026-12-26-viewers.md`.

## Global Constraints

- In-app and public text names no brand or product; the query tool is "your query tool" with
  `duckdb` in code style. Tests use synthetic names (`alpha.csv`, `src/beta.ts`, `gamma.pptx`) and
  synthetic content made by the tests or committed under `fixtures/viewers-4b/` by P4-S2.
- Initial JS ≤ 170 KiB gzip -9 (174,080 B) and CSS ≤ 20 KiB (the bundle budget gate). The plan
  adds at most 512 B of initial JS over its base by the gate's own measure: 0.11.0's 173,408 B
  (P4-S2 M1) during the lanes, so the lanes' cap is 173,920 B, and 0.12.0's measure on `main` at
  the merge for P4-T37 (the spec's final-review amendment 2). P4-S2 measured 251 B for
  `sendToSession`, `reviewSessions` and their context (P4-T21), which leaves P4-T36 about 260 B
  for the pane drop target; the shares are guidance, the gate and the cap bind. No room move
  comes first. Every new view and every grown one has its budget file in
  `app/ui/lazy-chunks.d/`, all written by P4-T21.
- No network calls or telemetry by the app or by a program it starts. The reader has no network
  crate in its tree; the query tool runs with extension downloads off and file access off after
  its load. No test reaches the network.
- No test runs the real query tool, reads the owner's home or config, or runs a built app binary.
  Every fake is a Rust program, so it runs with an empty environment and on the hosted Windows
  runner: host tests use the fake query tool `fake-query-tool` (crate `peroun-test-tools`, built by
  `cargo xtask check` and named in `PEROUN_FAKE_QUERY_TOOL`; each test copies it to
  `<tmp>/duckdb[.exe]`); the reader's own tests run the `peroun-reader` program built by cargo;
  host tests that need a reader run the same program through `PEROUN_READER`, and a crashing,
  hanging or slow reader through its test-only requests (`testCrash`, `testHang`, `testSlowRows`,
  `testEcho`, answered only with `"test": true` in `PEROUN_READER_LIMITS`). A test that finds
  `PEROUN_READER` or `PEROUN_FAKE_QUERY_TOOL` unset fails with a line naming the gate, never
  skips. Only P4-S2 and the `#[ignore]`d `real_query_tool_lockdown` run the real query tool, from
  `/tmp`, with a temporary `HOME`.
- Files are written only by a reject (`editor_save_routed`) and its undo (`editor_save`); the
  query tool's scratch folders are removed after each run.
- The reader and the query tool are argument lists, never a shell; the reader starts with an empty
  environment and the argument `--serve` only, and seals itself after opening its file; the query
  tool runs with `-bail` and its environment is `config::run::run_vars` of the login shell's
  (Plan 8's rule for a program the owner runs).
- Every host entry point a test or another lane calls is a function P4-T21 declares with its exact
  signature and dependencies as arguments; each consuming task copies the signature verbatim into
  its Interfaces section.
- Text from files, results, widget values and slides renders as text nodes; HTML only in Plan 4's
  sandboxed frame; colours from files only as `#rrggbb` the core checked.
- Light and dark from existing tokens plus the 16 `--ansi-*` tokens per theme P4-T21 adds; AA
  contrast; colour never the only signal; WAI-ARIA patterns for the tree, menus, toolbars, forms
  and dialogs; visible focus; animation only without `prefers-reduced-motion: reduce`.
- macOS, Windows and Linux; OS-specific code only in `#[cfg]` modules; paths through `Path`; CRLF
  tolerated. Windows-only tests (the job limit, the shell preview) run on the hosted Windows runner
  and are named in P4-T37's gate list.
- The owner's window rule holds for every check: no app window, no visible browser, no `open -a`,
  no `qlmanage -p`, no built app binary run; browser checks headless; anything needing a real
  window (the Linux previewer, the Windows preview on a real desktop) is a P2-T16 row.
- No lane edits a file the "Frozen after P4-T21" list below names, or another lane's file.
- Each feature task adds the changelog fragment its task file names.
- Commits: `test(<id>): …`, then `feat(<id>): …`; signed off (`-s`) with the `Co-Authored-By`
  trailer the orchestrator's instructions name; identity MrArnon `<max.polyakov.vrn@gmail.com>`
  only. Never `git stash`, never amend, never `--no-verify` (test authors in sparse trees
  excepted), always explicit pathspecs. Full SHAs in task front matter.
- Comments say why, briefly; no task ids in code, comments or test names.
- Hosted runners are slow: every timing assertion allows at least five times the measured time and
  none is under 2 s, except the limits under test, which are checked with injected clocks or
  injected limits (the reader takes smaller limits, never larger, from `PEROUN_READER_LIMITS`;
  the host starts it with an empty environment, so only tests set it).

## Review Focus

1. A change is one run of the whole-file hunk, found by one rule in the core that the overlay's
   `runs()` matches (P4-T27 `changes_match_the_fixtures`, P4-T28 `runs_match_the_core`). A reject
   writes only through `editor_save_routed`, only the one change, only when the file still
   has the hash the view read and the change its fingerprint; CRLF, UTF-16, a missing final line
   end and a config file (Plan 8's rule) are kept; undo writes by hash (P4-T27
   `reject_rebuilds_only_that_change`, `reject_keeps_line_ends_and_encoding`,
   `moved_changes_are_refused`, `changed_files_are_refused`, `config_files_reject_through_the_config_rule`,
   `read_only_and_lossy_files_refuse`; P4-T28 `undo_writes_back_by_hash`). The hash the view read
   is `viewer_text`'s, the editor's hash of the same bytes (P4-T21
   `viewer_text_hash_matches_the_editor`; P4-T28 `reject_calls_the_core_and_reloads`).
2. Nothing reaches an agent without the owner: Send only fills a message box (P4-T28
   `send_fills_the_draft_and_sends_nothing`, P4-T21 `send_to_session_appends_and_focuses`).
3. The reader's memory is capped on every system and its failures stay in the reader: a bomb ends
   the reader, never the app; the address-space limit on Linux and the job limit on Windows hold
   (P4-T22 `heap_cap_ends_the_reader`, `address_space_is_limited_on_linux`,
   `job_limits_memory_on_windows`, P4-T23 `a_crashed_reader_answers_the_fixed_line`).
4. The reader opens only granted files, by the same grant rules, writes nothing, and its tree holds
   no network crate; it starts with an empty environment and `--serve`; after its open it can grow
   no file, open no descriptor and start no program (P4-T22 `reader_applies_the_grant_rules`,
   `reader_tree_has_no_network_crate`, `the_reader_is_sealed_after_open`,
   `one_file_a_reader`; P4-T23 `readers_start_clean`,
   `pool_readers_run_in_a_limited_job`).
5. The app's build holds no Parquet code and no reader crate, and the gate's test runs keep the
   features apart (P4-T21 `app_tree_has_no_parquet`, `gate_runs_parquet_off_and_parquet_tests`,
   P4-T37's release check).
6. Pre-scans refuse forged headers before the library runs, and honest fixtures pass (P4-T23
   `forged_dimensions_are_refused`, `looping_sector_chains_are_refused`, `ods_repeat_bombs_are_refused`,
   `xlsb_boxes_are_bounded`, `honest_files_pass_the_pre_scans`).
7. The query tool loads one file, then can read or write nothing and change no setting; a failed
   lock line stops the run (`-bail`, the sentinel); dot lines never reach it; every value in the
   prelude is quoted by one function; its output, time and environment are capped and cleaned;
   its program is set only by the core's dialog (P4-T25 `standard_input_is_the_locked_prelude`,
   `a_failed_prelude_stops_the_run`, `dot_lines_are_refused`, `paths_are_quoted_and_checked`,
   `scratch_paths_are_quoted`, `output_caps_stop_the_run`, `queries_stop_at_the_limit`,
   `the_tool_environment_is_clean`, `the_program_comes_from_the_dialog`; the `#[ignore]`d
   `real_query_tool_lockdown`).
8. Filters hold their bounds and compose with sort and find (P4-T24 `filter_limits_hold_at_n_and_n_plus_one`,
   `sort_and_find_stay_inside_the_filter`).
9. HTML's frame keeps Plan 4's attributes and CSP; only relative files inside the root load, as
   `data:` URLs; scripts, frames and remote addresses never do (P4-T33
   `frame_attributes_are_unchanged`, `only_files_inside_the_root_load`, `remote_and_script_references_stay_out`,
   `base_elements_are_removed`, `html_limits_hold`).
10. Slide and widget content renders inert: text nodes, colours as checked `#rrggbb`, pictures
    only for named parts typed by their bytes (P4-T29 `colours_are_checked`, `media_only_for_named_parts`;
    P4-T31 `slide_text_is_inert`; P4-T32 `widget_values_are_text`).
11. The PDF library never fetches: `useWorkerFetch: false`, the map reader calls the core, and the
    core answers only listed names (P4-T34 `pdf_options_fetch_nothing`, `cmap_names_are_listed`).
12. A dropped path is opened only when the system dropped it, once (P4-T36
    `only_dropped_paths_open`, `a_drop_is_claimed_once`).
13. The Windows preview runs in the reader within its limits, never for a file kept in the cloud;
    the Linux previewer is an argument list (P4-T35 `windows_preview_runs_in_the_reader`,
    `cloud_files_get_no_preview`, `linux_previewer_arguments`).
14. Every Limits row is a named constant with a test at N and N + 1
    (`viewer_follow_up_limits_match_the_spec`, P4-T21).
15. None of the new chunks loads at start; initial JS ends within the plan cap (P4-T21
    `follow_up_slots_are_lazy`, P4-T37's fresh-load network check and bundle table).
16. No test touches the owner's home or config, runs the real query tool outside the ignored
    check, or runs a built app binary (P4-T21 `follow_up_tests_use_their_own_home`).
17. Stub tests live in per-lane files, each deleted by its lane's first test author; no frozen test
    asserts a stub (P4-T21's Tests).

## Owner decisions

The owner set the scope (`docs/tasks/P4-T20-viewers-follow-up.md`) and delegated every other call
on 2026-12-27. The spec's [Decisions](../specs/2026-12-31-viewers-follow-up.md#decisions) record
each as decision — why — cost if wrong. P4-S2's rulings amend the spec, this plan and the task
files before the lanes start.

## Lanes

The lanes run in parallel worktrees after P4-T21, except lane K, which branches from lane A's
reviewed P4-T23 commit (its Windows preview is a request the reader serves, through the pool's
`one_shot`, which P4-T23 writes). No two lanes edit the
same file; tasks within a lane run in the order listed, and `depends_on` records that order.

| Lane | Tasks, in order | Files the lane owns |
| --- | --- | --- |
| 0 — probe and interfaces | P4-S2 → P4-T21 | `docs/spikes/s10-viewers-follow-up-probe.md`, `fixtures/viewers-4b/**`, `spike/p4b/**` (ignored); then the files P4-T21 lists |
| A — reader process | P4-T22 → P4-T23 | `crates/peroun-reader/src/{serve,memory,open}.rs`, `crates/peroun-tables/src/parquet_table.rs` and `crates/peroun-tables/src/parquet_table/**` (the positional chunk reader), the bodies of `Job::limit_memory`, `Job::limit_active_processes` and `current_job_limits` in `crates/peroun-winproc/src/windows.rs` (one hunk, the three stubs P4-T21 puts at the end of the file; the rest of the file is frozen); tests: new `crates/peroun-reader/tests/{serve,memory,grant,seal,tree}.rs`, `crates/peroun-winproc/tests/job_memory.rs`, `crates/peroun-tables/tests/parquet_handle.rs`; then `crates/peroun-tables/src/{isolated,sheet,open}.rs`, `crates/peroun-tables/src/{sheet,prescan}/**`, `app/src-tauri/src/viewer/{isolated,kind}.rs`; tests: new `crates/peroun-tables/tests/{prescan,isolated}.rs`, `app/src-tauri/tests/viewer_isolated.rs`, the modified `app/src-tauri/tests/viewer_kinds.rs`; deletes `crates/peroun-reader/tests/stubs_a.rs` |
| B — filters and SQL (core) | P4-T24 → P4-T25 | `crates/peroun-tables/src/{lib,sort,find,filter,memory_table}.rs`, `app/src-tauri/src/viewer/query.rs`; tests: new `crates/peroun-tables/tests/{filter,memory_table}.rs`, `app/src-tauri/tests/{viewer_filter,viewer_query}.rs`, `crates/peroun-test-tools/fakes/fake_query_tool.rs` (the fake query tool; P4-T21's stub replaced); deletes `crates/peroun-tables/tests/stubs_b.rs` and `app/src-tauri/tests/stubs_4b_b.rs` |
| C — reject in the core | P4-T27 | `crates/peroun-git/src/hunks.rs`, `app/src-tauri/src/viewer/hunks.rs`; tests: new `crates/peroun-git/tests/hunks.rs`, `app/src-tauri/tests/viewer_hunks.rs`; deletes `app/src-tauri/tests/stubs_4b_c.rs` |
| D — documents core | P4-T29 → P4-T30 | `crates/peroun-docs/src/{layout,widgets,ansi,notebook}.rs`, `app/src-tauri/src/viewer/docs.rs`; tests: new `crates/peroun-docs/tests/{layout,widgets,ansi_spans}.rs`, `app/src-tauri/tests/viewer_layout.rs`; deletes `crates/peroun-docs/tests/stubs_d.rs` |
| E — slides UI | P4-T31 | `app/ui/src/viewer/slides/**` (not `limits.ts` or `SlideViewSlot.tsx`), `app/ui/src/viewer/office/{PptxView.tsx,office.css}`; tests: new `app/ui/tests/slides-viewer/**` |
| F — notebook UI | P4-T32 | `app/ui/src/viewer/notebook/**`; tests: new `app/ui/tests/notebook-widgets/**` |
| G — HTML UI | P4-T33 | `app/ui/src/viewer/html/**` (not `limits.ts`); tests: new `app/ui/tests/html-files/**` |
| H — PDF | P4-T34 | `app/ui/src/viewer/pdf/**` (not `limits.ts`), `app/src-tauri/src/viewer/cmaps.rs`; tests: new `app/ui/tests/pdf-outline/**`, `app/src-tauri/tests/viewer_cmaps.rs` |
| I — table UI | P4-T26 | `app/ui/src/viewer/table/**` (not `limits.ts` or `sql/SqlBarSlot.tsx`); tests: new `app/ui/tests/table-filters/**` |
| J — review UI | P4-T28 | `app/ui/src/viewer/code/**`, `app/ui/src/viewer/review/**` (not `limits.ts` or `ReviewSlot.tsx`); tests: new `app/ui/tests/code-review/**` |
| K — system previews (after P4-T23) | P4-T35 | `crates/peroun-reader/src/thumbnail.rs`, `crates/peroun-winproc/src/thumbnail.rs`, `app/src-tauri/src/viewer/preview.rs`, `app/ui/src/viewer/system/**` (not `SystemPreviewSlot.tsx`); tests: new `crates/peroun-reader/tests/thumbnail.rs`, `crates/peroun-winproc/tests/thumbnail.rs`, `app/src-tauri/tests/viewer_preview.rs`, `app/ui/tests/system-preview/**`; deletes `app/src-tauri/tests/stubs_4b_k.rs` |
| L — drop to open | P4-T36 | `app/ui/src/workspace/drop/**` (not `limits.ts`), `app/src-tauri/src/viewer/dropped.rs`; tests: new `app/ui/tests/pane-drop/**`, `app/src-tauri/tests/viewer_dropped.rs`; deletes `app/src-tauri/tests/stubs_4b_l.rs` |
| — (after the lanes) | P4-T37 | `app/src-tauri/tests/follow_up_end_to_end.rs`, `app/ui/src/demo/**`, `app/ui/tests/demo/**`, `docs/verification/plan-4b.md`, `docs/tasks/P2-T16-manual-checks-on-a-real-desktop.md`, `CONTEXT.md`, `docs/architecture.md`, `README.md`, `CHANGELOG.md`, `changelog.d/**`, version files, `docs/tasks/**` front matter |

Each feature task also adds its own `changelog.d/<name>.<kind>.md`; the names differ.

P4-T21 creates one stub test file per lane that fills stubs (`crates/peroun-reader/tests/stubs_a.rs`,
`crates/peroun-tables/tests/stubs_b.rs`, `crates/peroun-docs/tests/stubs_d.rs`,
`app/src-tauri/tests/stubs_4b_{b,c,k,l}.rs`). Each belongs to its lane, not to the frozen set: the
lane's first test author deletes it in the `test(<id>)` commit, before any stub is filled, so no
lane turns another's test red and implementers never edit a test.

Order: P4-S2 starts on `main` after 0.11.0; P4-T21 after P4-S2. Then every lane but K starts at
once; lane K branches from lane A's P4-T23 commit once its review has passed and merges after
lane A. Every function a lane calls in another lane's file exists as a compiled stub from P4-T21,
so no lane waits for another except by that branch point. Each lane merges after its own final
`cargo xtask check` on a rebase onto `main`. P4-T37 starts after all lanes have merged.

Frozen after P4-T21: `app/ui/src/api.ts`, `app/ui/src/viewer/{types,openFile,kinds,viewerApi}.ts`,
`app/ui/src/viewer/ViewerView.tsx`, every `limits.ts` the Limits table names under `app/ui/src`,
`app/ui/src/viewer/review/ReviewSlot.tsx`, `app/ui/src/viewer/slides/SlideViewSlot.tsx`,
`app/ui/src/viewer/table/sql/SqlBarSlot.tsx`, `app/ui/src/viewer/system/SystemPreviewSlot.tsx`,
`app/ui/src/viewer/image/ImageView.tsx`,
`app/ui/src/workspace/{Workspace,Pane,SettingsView}.tsx`, `app/ui/src/App.css`,
`app/ui/vite.config.ts`, `app/ui/tests/helpers/**`, `app/src-tauri/src/lib.rs`,
`app/src-tauri/src/viewer/{mod,tables,access,read,quicklook,limits,prefs,cmap_names}.rs`,
`app/src-tauri/src/settings.rs`,
`app/src-tauri/src/attachments/{mod,store}.rs`, `app/src-tauri/src/editor/{mod,save}.rs`,
`app/src-tauri/{tauri.conf.json,tauri.release.conf.json}`, `crates/peroun-tables/src/{api,model}.rs`,
`crates/peroun-git/src/lib.rs`, `crates/peroun-docs/src/lib.rs`,
`crates/peroun-reader/src/{lib,main,alloc}.rs`, `crates/peroun-reader-protocol/**`,
`crates/peroun-docs/src/limits.rs`, `crates/peroun-winproc/src/lib.rs`,
`crates/peroun-winproc/src/windows.rs` (all but the bodies of the three stubs at its end,
`Job::limit_memory`, `Job::limit_active_processes` and `current_job_limits`, lane A's),
`AGENTS.md`, `docs/adr/0017-windows-process-control.md`, `xtask/src/**`,
`.github/workflows/{ci,release}.yml`, `fixtures/viewers-4b/**`, every `Cargo.toml`, `Cargo.lock`,
`app/ui/package.json`, `package-lock.json`, `deny.toml`, `typos.toml`, `THIRD_PARTY_NOTICES.md`,
`docs/adr/README.md` and every lazy-chunk budget file. A lane that needs a change there reports it,
and the orchestrator makes it on `main` and rebases the lanes. P4-T21 writes the manifest
changes the lanes compile against before the freeze (spec decision 52): `serde` and `sha2` in
`crates/peroun-git/Cargo.toml` (with `serde_json` for its tests), `bytes` (optional, under
`parquet`) in `crates/peroun-tables/Cargo.toml`, and `serde` (Windows only) in
`crates/peroun-winproc/Cargo.toml`.

Cross-lane facts that hold without shared files:

- Every new IPC command exists from P4-T21, registered in `lib.rs` through `viewer/mod.rs`, and
  answers `NOT_AVAILABLE` ("Not available yet") until its lane replaces the stub. UI lanes test
  against mocks of `viewer/viewerApi.ts`, so no UI task waits for the core.
- `viewer/tables.rs` holds `TableOps` (`info`, `select_sheet`, `set_header`, `rows` (the page
  with the file's row numbers), `sort`, `find`, `filter`, `close`), implemented there for
  `peroun_tables::Table`; `TableState` keeps `Box<dyn TableOps + Send>` per table id, so lane A's
  `ReaderTable`, lane B's result tables and Plan 4's tables share every table command, and
  `rows_with` fills `TableRows.numbers` for each. `insert_result` and `close_result` keep one
  result a source table and never evict a table with a live result. `table_open` asks
  `isolated::open_isolated` (lane A; until then "not supported") for a granted file whose kind
  says `isolated`. `CellRef` is `peroun_reader_protocol::CellRef`, re-exported.
- `peroun-tables`' frozen surface is `api.rs` (re-exported by `lib.rs`): the filter, page and
  pre-scan types and constants, `IsolatedFormat`, and `Table::open_isolated` (`#[cfg(feature =
  "reader")]`), which calls lane A's `isolated::open` and
  sets the table's `isolated` flag. `model.rs` (frozen) gains `Format::{Xls, Xlsb, Ods}` and the
  `serde` derives; `lib.rs` (lane B's) gains, from P4-T21, `Reader::Memory`, the `isolated`
  field and the stubs `Table::filter` (`TableError::Unsupported`), `filter_with_limit`,
  `row_numbers` (the plain offsets), `from_rows` (an empty table); `isolated::open` answers
  `Unsupported` and every pre-scan passes until lane A. The feature `reader` (`parquet` and the
  pre-scans) is enabled only by `peroun-reader`.
- `peroun-reader-protocol` (frozen, real from P4-T21) holds `Op`, `Request`, `Answer`, the codec for
  both directions, `Limits` and every reader and preview constant; the app and the reader both
  depend on it. `peroun-reader`'s `main.rs` holds the global `Cap<System>` allocator and calls
  `serve::main(&ALLOC)`, whose stub answers every request "Not available yet";
  `thumbnail::answer` answers "The system has no preview for this file" until lane K.
- The host finds the reader by `reader_program()` (next to the app's own executable, or
  `PEROUN_READER` in tests), real from P4-T21. `lib.rs` manages a `ReaderPool` built from it (a
  missing reader answers `READER_MISSING` on open), a `QueryToolState` and a thread that calls
  `ReaderPool::sweep_idle` every `READER_SWEEP`; `ReaderPool` (lane A) is the only code that
  starts the reader, and lane K's `viewer_system_preview` asks the pool for a one-shot reader.
- `viewer/read.rs` sets `ViewerFile.quickLook` from `quicklook::available()`: true on macOS, and
  on Linux when `preview::linux_previewer` (lane K; P4-T21's stub answers `None`) found the
  previewer. The check runs once on a thread `lib.rs` starts at setup
  (`quicklook::start_linux_check`), never on the read path; `quicklook::linux_gdbus` answers
  `None` until it is done. On Linux `preview_command` answers
  `preview::linux_command(gdbus, path)` (lane K), so the header's button reaches lane K's argument
  list through Plan 4's `viewer_quick_look` and its one-at-a-time state.
- `peroun_git::hunks::{changes, revert_text}` are stubs (an empty list; `Err(Moved)`) until
  lane C; a change is one run of the whole-file hunk with Plan 4's `runs()` rule, `changes` is the
  one function the UI's runs must match, so lane J's mocks take changes and fingerprints from the
  fixtures P4-S2 makes with it.
- `sendToSession` and `reviewSessions` are real from P4-T21 on `SessionLinksContext`
  (`viewer/openFile.ts`), which the workspace provides per tab beside `OpenFileContext` (it
  appends to `sessionStore`'s draft and focuses the chat tab); `OpenFile` is unchanged, and
  `agentBusy` is the prop the workspace already passes; lane J calls them through its slot props.
- `viewer_text`'s `TextContent` carries `hash` (the editor's SHA-256 of the bytes read) from
  P4-T21, and `ReviewSlotProps` carries `baseHash` and `ends`, so lane J's Reject sends the hash of
  the text shown and its Undo keeps the line ends.
- `ViewerView.tsx` mounts `SystemPreviewSlot` in the `other` branch, and `ImageView.tsx` in its
  undecodable state (lane K fills it); `ViewerView.tsx` passes
  `agentBusy` and `sendToSession` to `CodeView` (lane J); `Pane.tsx` mounts lane L's
  `PaneDropTarget` from `workspace/drop/PaneDrop.tsx`, a stub that renders nothing until lane L.
- `SettingsView.tsx` mounts `QueryToolSetting` from `viewer/table/QueryToolSetting.tsx` in a
  "Viewers" section; lane I fills it, lane B's `query_tool*` commands answer it.
- `app/ui/vite.config.ts` copies `pdfjs-dist`'s `cmaps/` into `assets/pdf-cmaps/` and P4-T21
  writes the built list `app/src-tauri/src/viewer/cmap_names.rs` from it (a test checks the two
  agree); lane H reads the files through the asset resolver.
- `fixtures/viewers-4b/**` (P4-S2: Parquet, `.xls`, `.xlsb`, `.ods` honest and hostile files,
  decks with layouts, notebooks with widget state and ANSI, HTML pages with files, a PDF with an
  outline and one needing a map, hunk fixtures with fingerprints) is read-only for every lane.

### Shared files

Plans 5b, 6b and 8b were designed at the same time. Plan 8b released first (0.12.0); this plan
releases 0.13.0 after merging `main` at 0.12.0; Plans 5b and 6b release later. These files are
edited here and may be edited there; a later plan rebases onto 0.13.0 and keeps both plans' edits:

- Every plan's interfaces and release tasks: `app/src-tauri/src/lib.rs`, `app/src-tauri/src/state.rs`
  (if a plan adds state), `app/ui/src/api.ts`, every `Cargo.toml`, `Cargo.lock`,
  `app/ui/package.json`, `package-lock.json`, `THIRD_PARTY_NOTICES.md`, `app/ui/lazy-chunks.d/**`,
  `app/ui/vite.config.ts`, `app/ui/tests/helpers/**`, `xtask/src/{check,budget,bundle}.rs`,
  `.github/workflows/{ci,release}.yml`, `app/src-tauri/tauri.conf.json`, `CHANGELOG.md`,
  `changelog.d/**`, the version files, `README.md`, `CONTEXT.md`, `docs/architecture.md`,
  `docs/tasks/P2-T16-manual-checks-on-a-real-desktop.md`, `docs/tasks/README.md` (generated),
  `app/ui/src/demo/**`, `app/ui/tests/demo/**`, `docs/adr/README.md`.
- Plan 5b (editor): `app/ui/src/viewer/{ViewerView.tsx,viewerApi.ts,types.ts,openFile.ts}` and
  `app/ui/src/viewer/code/**` (language features while reading), `app/ui/src/changes/**` and
  `crates/peroun-git/src/{lib,changes}.rs` (staging and discarding), `app/src-tauri/src/editor/{mod,save}.rs`
  and `crates/peroun-edit/**` (Save As, backups), `app/src-tauri/src/viewer/access.rs`,
  `app/ui/src/workspace/{Workspace,Pane,store}.tsx`.
- Plan 6b (other agents): `app/ui/src/chat/sessionStore.ts` and `app/ui/src/workspace/Workspace.tsx`
  (`sendToSession` appends to the draft), `crates/peroun-winproc/src/{lib,windows}.rs`.
- Plan 8b (configuration): `app/src-tauri/src/config/**` is not edited here; a reject of a config
  file goes through it unchanged.
- `app/ui/src/workspace/SettingsView.tsx` (a "Viewers" section) and `app/src-tauri/src/viewer/prefs.rs`
  (the query tool's path in the app's own `viewers.json`; `settings.rs` is unchanged).
- `app/src-tauri/src/attachments/{mod,store}.rs` (the drop log's claim, shared with viewer drops).
- The spike number: this plan's probe takes `docs/spikes/s10-…`; later probes take s11 on.

---

### P4-S2: Viewers follow-up probe (lane 0, first)

Measurements first: the first chunk's room at 0.11.0 and the planned graph (the pane drop target,
`sendToSession`), the new and grown chunks (M1); the reader's size per target, the app's growth
from the character maps, and the Windows features' cost (M2). Then: the reader's memory limits per
system, the allocator cap on a bomb and whether macOS enforces `RLIMIT_AS` (E1); the bundler's
external binary in `cargo xtask check` and the release build (E2); the query tool's lockdown, run
from `/tmp` with a temporary home: each refusal, the version floor, the output shape, the spill
folder, no connection (E3); the PDF library's map reader option in `pdfjs-dist` 6.5.438 with
`useWorkerFetch: false`, and the asset resolver's bytes (E4); `DOMParser`'s inertness and the
reference rewriting in the headless engines (E5); slide layout facts from synthetic decks (E6);
widget state shapes (E7); the shell's image factory on the hosted Windows runner and the Linux
previewer's bus call in a container (E8); changes, fingerprints and the reject text from synthetic
repositories (E9); the real-app rows to P2-T16 (E10). Done: the spike document,
`fixtures/viewers-4b/**` with its README, and the rulings applied.

### P4-T21: Interfaces and room (lane 0, after P4-S2)

Every type, constant, line, stub, command registration, slot and placeholder; the room move M1
names, if any; the `peroun-reader-protocol` crate (real), the `peroun-reader` crate with
`main.rs` and the stub serve loop, and `peroun-test-tools` with its stub fake; `peroun-tables`'
`api.rs`, the new formats and the `serde` derives; the reader in the release configuration
(`tauri.release.conf.json`) staged by `cargo xtask bundle-prep`, the reader's `alloc.rs` (its
bounded allocator, real), xtask (the reader and the fakes built first, the two test invocations)
and the workflows; `TableOps`, the
table routing and the result pinning; `reader_program()`, the managed pool, the query tool state,
the sweep thread and `viewers.json`; the Windows unsafe-code row and ADR 0017's amendment;
`sendToSession` and `reviewSessions`; the mounts in `ViewerView`, `ImageView`, `Pane` and
`SettingsView`, and `quickLook` on Linux; the `--ansi-*` tokens; the map copy and its list; chunk budgets;
dependencies and notices. **Tests:** `viewer_follow_up_limits_match_the_spec`,
`ui_follow_up_limits_match_the_spec`, `follow_up_types_serialise_in_camel_case`,
`reader_protocol_round_trips`, `reader_program_is_found_next_to_the_app`,
`app_tree_has_no_parquet`, `gate_runs_parquet_off_and_parquet_tests`,
`follow_up_commands_are_registered`, `table_ops_serve_in_process_tables`,
`results_never_evict_their_source`, `viewer_prefs_round_trip`, `reader_pool_is_managed`,
`quick_look_follows_the_previewer`, `viewer_text_hash_matches_the_editor`,
`cmap_names_match_the_copied_files`, `ansi_tokens_meet_contrast`,
`send_to_session_appends_and_focuses`, `review_sessions_list_folder_sessions_first`,
`agent_busy_follows_folder_turns`, `table_source_follows_the_header`,
`follow_up_slots_are_lazy`, `follow_up_wrappers_invoke_their_commands`,
`initial_code_calls_no_follow_up_wrapper`, `follow_up_tests_use_their_own_home`,
`query_tool_setting_is_mounted`, `pane_drop_target_is_mounted`, `system_preview_slot_is_mounted`;
and the per-lane stub tests (`lane_a_stubs_answer_not_available`,
`lane_b_stubs_answer_not_available`, `lane_c_stubs_answer_not_available`,
`lane_d_stubs_answer_not_available`, `lane_k_stubs_answer_not_available`,
`lane_l_stubs_answer_not_available`), which their lanes delete.

### P4-T22: The reader program (lane A)

The serve loop over the protocol; the memory limits per system (the cap, `RLIMIT_AS`, the job's
`limit_memory`); the seal after open (`RLIMIT_FSIZE`, `RLIMIT_NOFILE`, no new privileges, one
active process); the test-only requests; the time and line rules; opening granted files with the
grant rules; Parquet through `peroun-tables`, read through one shared handle with positional
reads so the seal holds. **Tests:** `serve_answers_each_request_in_order`,
`bad_lines_end_the_reader`, `the_reader_is_sealed_after_open`, `sealed_parquet_reads_every_column`,
`parquet_reads_never_duplicate_the_handle`, `one_file_a_reader`,
`test_requests_need_the_test_flag`, `job_limits_processes_on_windows`, `job_limits_are_read_back`,
`long_lines_end_the_reader`, `stdin_closed_ends_the_reader`, `close_ends_the_reader`,
`heap_cap_ends_the_reader`, `smaller_limits_come_from_the_environment`, `larger_limits_are_ignored`,
`address_space_is_limited_on_linux`, `job_limits_memory_on_windows`,
`reader_applies_the_grant_rules`, `reader_writes_nothing`, `reader_tree_has_no_network_crate`,
`parquet_opens_in_the_reader`, `brotli_is_not_supported`.

### P4-T23: Isolated tables in the host, and pre-scans (lane A)

The pre-scans for `.xls`, `.xlsb` and `.ods`; `open_isolated`; kinds `table` for the isolated
formats; the host's `ReaderPool` and `ReaderTable` with their limits, the fixed line on failure and
the reopen at the view's place. **Tests:** `forged_dimensions_are_refused`,
`looping_sector_chains_are_refused`, `sector_counts_are_bounded`, `stream_sizes_are_bounded`,
`biff_records_are_bounded`, `shared_string_counts_are_bounded`, `xlsb_boxes_are_bounded`,
`ods_repeat_bombs_are_refused`, `ods_single_repeats_are_bounded`, `honest_files_pass_the_pre_scans`,
`prescan_limits_hold_at_n_and_n_plus_one`, `xls_xlsb_ods_open_isolated`,
`isolated_formats_are_tables`, `isolated_tables_page_sort_and_find`,
`a_crashed_reader_answers_the_fixed_line`, `the_app_goes_on_after_a_reader_crash`,
`slow_readers_are_killed_at_the_limit`, `readers_start_clean`, `pool_holds_at_most_four`,
`idle_readers_end`, `a_reopened_reader_returns_to_its_place`, `closing_the_tab_ends_the_reader`,
`one_shot_serves_one_request`, `a_missing_reader_says_so`, `pool_readers_run_in_a_limited_job`.

### P4-T24: Filters in the core (lane B)

Column conditions, the any-cell text, AND, the row-number list within the sort bound, filtering on
a worker thread while counting, a new filter stopping the running one, sort and find inside the
filter; in-memory result tables. **Tests:** `every_operator_by_column_type`,
`numbers_and_dates_compare_as_values`, `conditions_combine_with_and`,
`any_cell_text_matches_any_column`, `filter_limits_hold_at_n_and_n_plus_one`,
`too_many_rows_to_filter`, `sort_and_find_stay_inside_the_filter`, `row_numbers_stay_the_files`,
`filters_run_while_counting`, `a_new_filter_stops_the_running_one`,
`sheet_and_header_reset_the_filter`, `result_tables_page_sort_and_find`,
`table_filter_answers_the_filtered_count`, `filters_survive_a_reload`.

### P4-T25: SQL through the query tool (lane B)

Finding the tool, its version floor, the choice through the core's dialog; the locked run: its
arguments, standard input, path quoting, dot lines refused, the scratch folder, the environment,
the caps, the time limit and Stop; results as a result table. **Tests:**
`the_tool_is_found_on_the_login_path`, `the_version_floor_is_checked`,
`the_program_comes_from_the_dialog`, `use_found_resets_the_choice`, `arguments_are_exact`,
`standard_input_is_the_locked_prelude`, `parquet_and_xlsx_preludes`,
`xlsx_needs_the_installed_extension`, `a_failed_prelude_stops_the_run`, `dot_lines_are_refused`,
`paths_are_quoted_and_checked`, `scratch_paths_are_quoted`,
`control_characters_in_paths_are_refused`, `verbatim_paths_are_plain_for_the_tool`,
`results_become_a_table`,
`results_are_cut_at_the_row_limit`, `errors_show_their_first_characters`,
`output_caps_stop_the_run`, `queries_stop_at_the_limit`, `stop_ends_the_run`,
`one_query_a_table_two_at_once`, `the_tool_environment_is_clean`, `scratch_folders_are_removed`,
`query_limits_hold_at_n_and_n_plus_one`; ignored: `real_query_tool_lockdown`.

### P4-T26: Filters and SQL in the grid (lane I)

The filter row with its condition menus, the any-cell field, the status and Clear, the progress
line; the lazy SQL bar with Run, Stop, results, errors and Back; the query tool row in Settings;
the isolated tables' status line. **Tests:** `filter_row_fields_per_column`,
`condition_menu_by_column_type`, `typing_filters_after_the_pause`, `any_cell_field`,
`status_shows_filtered_of_total`, `clear_filters`, `filtering_progress_and_change`,
`filter_limits_are_checked_before_sending`, `sql_bar_runs_and_shows_results`, `back_to_the_file`,
`sql_errors_are_text`, `stop_a_running_query`, `sql_needs_a_usable_tool`,
`query_tool_setting_shows_and_chooses`, `isolated_tables_say_so`, `sql_bar_is_lazy`,
`filter_fields_are_labelled`.

### P4-T27: Reject in the core (lane C)

Changes (the runs of the whole-file hunk) and their fingerprints; the reject text of one run,
rebuilt from the whole-file diff and the file; refusals (moved,
changed, new file, outside a repository); the save through `editor_save_routed` with the
encoding and line ends kept. **Tests:** `changes_match_the_fixtures`, `changes_follow_the_ui_rule`,
`fingerprints_change_with_the_lines`, `revert_first_middle_and_last_changes`,
`revert_without_a_final_line_end`, `new_files_are_refused`, `moved_changes_are_refused`,
`reject_rebuilds_only_that_change`, `reject_keeps_line_ends_and_encoding`,
`changed_files_are_refused`, `config_files_reject_through_the_config_rule`,
`read_only_and_lossy_files_refuse`, `files_outside_a_repository_refuse`,
`reject_answers_the_text_before`.

### P4-T28: Comments, accept and reject in the code viewer (lane J)

Comment boxes and cards in the three modes, the review bar, the review text, Send into a session's
draft and Copy, discard on close; Accept with its marks and count, Accept all; Reject and Undo,
their refusals and the keys; the lazy `ReviewParts`. **Tests:** `comment_on_a_line_and_a_range`,
`comment_on_removed_lines`, `comments_in_both_diffs`, `review_text_has_its_shape`,
`mentions_are_written_as_the_message_box_writes_them`, `quotes_are_capped`, `review_limits_hold`,
`session_menu_lists_folder_sessions`, `send_fills_the_draft_and_sends_nothing`,
`no_session_offers_copy`, `changed_lines_are_marked`, `closing_with_comments_asks`,
`accept_marks_and_counts`, `accept_all`, `accepts_follow_fingerprints`,
`runs_match_the_core`,
`reject_calls_the_core_and_reloads`, `undo_writes_back_by_hash`, `refused_shows_the_core_line`,
`reject_is_off_during_a_turn_and_with_edits`, `moved_and_changed_answers_reload`, `review_keys`,
`review_controls_are_named`, `review_parts_are_lazy`.

### P4-T29: Slide layout in the core (lane D)

The layout model: deck size, backgrounds, shapes with geometry, fills and lines, text with
paragraph and run styles, placeholders inherited from layouts and masters, theme colours and their
modifiers, tables, groups, pictures by part, fallbacks, labelled missing shapes, the bounds;
`slides_layout` and `slides_media`. **Tests:** `deck_size_and_slide_order`,
`layouts_match_the_fixtures`,
`shapes_keep_position_size_and_rotation`, `placeholders_inherit_from_layout_and_master`,
`theme_colours_and_modifiers`, `colours_are_checked`, `text_runs_and_paragraph_styles`,
`autofit_scale`, `tables_with_spans`, `groups_nest_within_depth`, `pictures_name_their_parts`,
`alternate_content_takes_the_fallback`, `unsupported_shapes_are_labelled`,
`layout_bounds_hold_at_n_and_n_plus_one`, `dtds_are_refused`,
`layout_answers_for_a_granted_deck`, `media_only_for_named_parts`, `media_type_from_bytes`,
`media_size_is_bounded`.

### P4-T30: Notebook widgets and coloured output in the core (lane D)

ANSI spans for streams, plain results and tracebacks; widget views resolved to saved state for
every listed model, containers, outputs, images from buffers, loops cut, bounds. **Tests:**
`sgr_colours_and_styles`, `bright_256_and_true_colours_map_to_sixteen`,
`resets_and_other_sequences`, `spans_are_capped`, `views_resolve_to_saved_state`,
`every_listed_model`, `containers_nest_within_depth`, `missing_state_is_said`,
`unknown_models_are_named`, `loops_are_cut`, `widget_bounds_hold`,
`widget_images_count_toward_image_bounds`, `values_are_cut_to_text`.

### P4-T31: Slides with layout (lane E)

The Slides and Outline switch, the lazy `SlideView` drawing each slide to scale as it scrolls into
view, shapes, text, tables, groups, pictures loaded four at a time, labelled missing shapes,
hidden slides and notes. **Tests:** `slides_are_the_default_when_the_layout_reads`,
`outline_when_it_does_not`, `switch_is_kept`, `slides_scale_to_width_and_fit`,
`shapes_draw_at_their_place`, `text_runs_style`, `tables_and_groups`,
`pictures_load_lazily_four_at_a_time`, `missing_shapes_are_labelled`, `slide_text_is_inert`,
`hidden_slides_and_notes`, `slide_view_is_lazy`.

### P4-T32: Notebook widgets and coloured tracebacks (lane F)

Spans drawn with the `--ansi-*` tokens; widgets as still controls with their note; containers,
tabs and accordions; HTML widgets in the sandboxed frame; the missing-widget lines. **Tests:**
`coloured_spans_use_the_ansi_tokens`, `tracebacks_are_coloured`, `plain_text_without_spans`,
`widgets_draw_as_still_controls`, `containers_and_tabs_lay_out`, `html_widgets_use_the_frame`,
`widget_values_are_text`, `missing_widgets_say_why`, `saved_state_note_once_a_cell`.

### P4-T33: HTML with its files (lane G)

The inert parse, the references collected and read within the root, stylesheets and imports
inlined, `url()`, images, posters and fonts as `data:` URLs, `<base>` removed, the caps, the
switch and the counts. **Tests:** `stylesheets_are_inlined`, `imports_follow_three_levels`,
`css_urls_become_data_urls`, `images_srcset_and_posters`, `fonts_load_through_font_face`,
`only_files_inside_the_root_load`, `remote_and_script_references_stay_out`,
`base_elements_are_removed`, `html_limits_hold`, `frame_attributes_are_unchanged`,
`without_its_files_switch`, `loaded_and_skipped_counts`, `probe_ids_are_closed`,
`reload_reads_every_file`.

### P4-T34: PDF outline and character maps (lane H)

The outline panel as a tree with its bounds and moves; the map reader in the library's options
and `viewer_pdf_cmap` over the embedded files. **Tests:** `outline_panel_lists_items`,
`outline_moves_to_pages`, `outline_bounds_hold`, `external_outline_items_are_inert`,
`pdf_options_fetch_nothing`, `the_map_reader_calls_the_core`, `cmap_names_are_listed`,
`cmap_bytes_come_from_the_assets`, `unknown_names_are_refused`.

### P4-T35: System previews on Windows and Linux (lane K, after P4-T23)

The shell's still preview in the reader (`thumbnail`), the host's one-shot request, the preview
in the `other` view and for undecodable images; the Linux previewer's check and argument list for
`viewer_quick_look`. **Tests:** `windows_preview_runs_in_the_reader`, `cloud_files_get_no_preview`,
`preview_bounds_hold`,
`no_handler_says_so`, `system_preview_asks_a_one_shot_reader`, `linux_previewer_arguments`,
`linux_previewer_uses_the_login_path`, `no_previewer_no_button`,
`linux_quick_look_runs_the_command`,
`preview_button_on_windows_other_files`, `preview_shows_as_an_image`,
`undecodable_images_offer_the_preview`, `linux_quick_preview_in_the_header`.

### P4-T36: Drop to open (lane L)

The pane drop target and its outline, the message box's own drop first, `viewer_open_dropped`
claiming the drop log, the cap, folders. **Tests:** `only_dropped_paths_open`,
`a_drop_is_claimed_once`, `drops_expire`, `dropped_files_are_their_own_root`,
`folders_are_counted_not_opened`, `drop_cap_holds`, `pane_shows_drop_to_open`,
`message_box_drops_win`, `dropped_files_open_in_that_pane`, `more_than_ten_say_so`,
`folders_say_where_they_open`.

### P4-T37: Verification and 0.13.0 (after the lanes)

Superseded by Plan 9's P9-T16 (`docs/plans/plan-9-release-1-0.md`): Plan 4b releases with Plan 9
as 1.0.0 after one test round, and 0.13.0 is never tagged. The list below is what P9-T16 runs for
Plan 4b.

- [ ] Gates on merged `main`, with the hosted Windows runner's result for the Windows-only tests;
  the cross-lane tests (`isolated_tables_filter_end_to_end`, `isolated_parquet_queries_end_to_end`,
  `reject_then_undo_end_to_end`, `dropped_file_opens_end_to_end`, `windows_preview_end_to_end`);
  bundle and binary tables against 0.12.0 (initial JS and the release app binary on macOS arm64,
  measured on `main` before the merge), with the reader's size per target; the release check
  that the app's tree holds no Parquet crate.
- [ ] Demo scenes for each feature; headless checks at three sizes in both themes; no new chunk
  at start; no request outside the app, on load and while interacting; findings fixed in one wave.
- [ ] `docs/verification/plan-4b.md`; P2-T16 manual checks; `CONTEXT.md`, architecture, README.
- [ ] Changelog; version 0.13.0; push, tag `v0.13.0`, release workflow, tap, bucket, README links.

## Deferred

Plan 4c (`P4-T38`, planned): the rows of the spec's
[Not in this plan](../specs/2026-12-31-viewers-follow-up.md#not-in-this-plan), each with the
condition that brings it back.
