---
id: P4-T37
title: "Verification and 0.13.0 (superseded by P9-T16)"
plan: plan-4b-viewers-follow-up
status: done
depends_on: [P4-T22, P4-T23, P4-T24, P4-T25, P4-T26, P4-T27, P4-T28, P4-T29, P4-T30, P4-T31, P4-T32, P4-T33, P4-T34, P4-T35, P4-T36, P9-T16]
test_commit: 92b03c3c633b441d97e30dd8da6efb7a696eeaee
feat_commit: 632834b0bcb0fc29d8143fc26923068b5a9f6caa
---

# P4-T37: Verification and 0.13.0

> **Superseded by [P9-T16](P9-T16-verification-and-1-0-0.md).** The owner decided on 2026-12-28
> that Plan 4b releases together with Plan 9 as 1.0.0, after one test round. 0.13.0 is never
> tagged. This task's demo scenes, browser checks, cross-lane tests and carried items are on
> `main`, and its gates and measurements are recorded in `docs/verification/plan-4b.md` there
> (`0715d3f4`); P9-T16 runs them again in the 1.0.0 round and marks the record released in 1.0.0.
> Its release steps below (0.13.0, its tag, its version, the push of `main`, the tap and the bucket)
> are not run: 1.0.0 goes to `release/1.0.0` under the owner's release rule. P9-T16 marks this task
> done.

Runs on `main` after every lane of Plan 4b has merged. Plan 8b released 0.12.0 first, so Plan 4b
releases as 0.13.0 on top of it (the spec's final-review amendment 2): `main` at 0.12.0 is merged
into the Plan 4b branch first, and the plan cap is re-measured from it. The browser demo with the
test browser driver, headless, is used for the visual check, as for 0.11.0. Tag and push without
asking, as the owner said for each release.

## Files

- Create: `docs/verification/plan-4b.md`, `app/src-tauri/tests/follow_up_end_to_end.rs` (below)
- Modify: `app/ui/src/demo/**` (new scenes and the mocked core's answers for the new commands),
  `app/ui/tests/demo/**` (their keys), `docs/tasks/P2-T16-manual-checks-on-a-real-desktop.md`,
  `CONTEXT.md`, `docs/architecture.md`, `README.md` (features, and the version in the Linux
  commands), `CHANGELOG.md`, `changelog.d/**` (fragments removed), `docs/tasks/*.md` front matter
- Version 0.13.0 in the files the previous release changed, plus
  `crates/{peroun-reader,peroun-reader-protocol,peroun-test-tools}/Cargo.toml`
- Screenshots stay outside the repository (for example `/tmp/peroun-4b-shots/`).

## Behaviour

### Demo scenes

New states in `app/ui/src/demo/scenes.ts`, synthetic names served by the demo's mocked core, each
reachable as `demo.html?state=<id>`:

| State | Shows |
| --- | --- |
| `review-comments` | A code file in File mode with two changes, one accepted, two comments and the review bar's session menu open |
| `review-diff` | The side-by-side diff with a comment on removed lines and Reject on a change |
| `table-filters` | A CSV with the filter row, two conditions, "1,234 of 12,345 rows" |
| `table-sql` | The SQL bar with a result and the cut line |
| `table-isolated` | A Parquet table with "Read in a separate process" |
| `html-files` | An HTML page with an inlined stylesheet, image and font, and "3 files not loaded" |
| `slides-layout` | A deck as slides: title, bullets, a picture, a table, a chart box |
| `notebook-widgets` | A cell with a slider, a dropdown and an `HBox`, and a coloured traceback |
| `pdf-outline` | A PDF with the outline panel open |
| `system-preview` | The `other` view with a still preview (Windows look) |
| `pane-drop` | A pane outlined with "Drop to open" |

### Browser checks

On the demo build with the test browser driver, headless: every new scene plus `chat`, `settings`
and `editor`, in light and dark, at 1280×800, 900×700 and 1280×1200; the page-scroll assertions of
P3-T18 at each size; in `review-comments`, `table-filters` and `slides-layout` no element sticks out
of its box; the network log of a fresh load shows none of `ReviewParts`, `SqlBar`, `SlideView` or
`SystemPreview`; with each new scene open the log shows no request outside the app's origin, and
neither while the check interacts: Add comment, Send to session, Accept and Reject in
`review-comments`; typing a filter in `table-filters`; Run in `table-sql`; "Without its files" in
`html-files`; Outline items in `pdf-outline`; Slides and Outline in `slides-layout`. Findings are
fixed in one wave and shot again.

### Cross-lane tests

`app/src-tauri/tests/follow_up_end_to_end.rs` checks what no single lane could, with temporary
folders, the real `peroun-reader` through `PEROUN_READER` (built by `cargo xtask check`), the fake
query tool of P4-T25 and a test repository made with git:

- `isolated_tables_filter_end_to_end`: an `.ods` fixture opened through `table_open`'s function,
  filtered through `TableState::filter` (lane B's filter inside lane A's reader), sorted and found.
- `isolated_parquet_queries_end_to_end`: a Parquet fixture's `TableSource` gives the
  `read_parquet` prelude to the fake tool, and its result table pages.
- `reject_then_undo_end_to_end`: a file of three changes; `git_file_diff_full`'s one hunk carries
  three `changes` (lane C's, through the host's hunks); the second's `ChangeRef` feeds
  `change_revert_with`; the file loses that change only; `editor_save_with` of `before` restores
  it byte for byte.
- `dropped_file_opens_end_to_end`: `DropLog::record` as the window event records it, then
  `open_dropped_with`, then `viewer_text` on the answered id.
- `windows_preview_end_to_end` (`#[cfg(windows)]`, hosted runner): `system_preview_with` through
  the real reader on a synthetic `.png`.

#### Interfaces

Copied verbatim from P4-T21 (and Plans 4, 5 and 8, unchanged):

```rust
pub fn open_isolated(tables: &TableState, pool: &ReaderPool, granted: &Granted,
    format: IsolatedFormat) -> Result<TableInfo, String>;
impl TableState {
    pub fn filter(&self, table_id: &str, filter: Option<TableFilter>) -> Result<TableInfo, String>;
    pub fn source_of(&self, table_id: &str) -> Option<TableSource>;
}
pub fn query_with(deps: &QueryDeps<'_>, table_id: &str, sql: &str) -> Result<QueryOutcome, String>;
pub fn change_revert_with(deps: &ConfigDeps<'_>, id: &str, cwd: &str, change: &ChangeRef,
    base_hash: &str,
    diff: &dyn Fn(&str, &str) -> Result<peroun_git::FileDiff, String>)
    -> Result<RevertOutcome, String>;
pub fn editor_save_with(state: &ViewerState, id: &str, text: &str, base_hash: &str,
    ends: WriteEnds, known: &[PathBuf]) -> Result<SaveOutcome, String>;     // Plan 5
pub fn open_dropped_with(state: &ViewerState, drops: &DropLog, paths: &[PathBuf], now: Instant)
    -> Result<DroppedOpen, String>;
pub fn system_preview_with(state: &ViewerState, pool: &ReaderPool, id: &str)
    -> Result<Vec<u8>, String>;
impl DropLog { pub fn record(&self, paths: Vec<PathBuf>, at: Instant); }   // Plan 3c
```

### Manual checks added to P2-T16

A "Viewers follow-up (0.13.0)" list, on macOS, Windows and Linux: comments sent from a real diff
into a real session's message box, then sent by hand; a reject and its undo on a file the agent just
wrote; a filter and a query on a large CSV with the owner's installed query tool (and the "no query
tool" state on a machine without it); a Parquet, an `.xls`, an `.xlsb` and an `.ods` file of the
owner's; an HTML page with its stylesheet and images; a real deck as slides; a notebook with widgets
and a coloured traceback; a PDF with an outline and one with Japanese text; the Windows still
preview of a word-processor document and a video; the Linux previewer on a desktop that has it;
dropping files from the system's file manager on a pane and on a message box; P4-S2's E10 rows.

### Release

- Gates on merged `main`: `cargo xtask check`, `cargo xtask linux` and `cargo xtask windows-check`,
  each with its result and duration; the hosted Windows runner's result for the Windows-only tests
  (`job_limits_memory_on_windows`, `job_limits_processes_on_windows`, `job_limits_are_read_back`,
  `verbatim_paths_are_plain_for_the_tool`, `readers_start_clean`,
  `pool_readers_run_in_a_limited_job`, `windows_preview_runs_in_the_reader`,
  `cloud_files_get_no_preview`, `windows_preview_end_to_end`, and the query tool's Windows kill path
  in `queries_stop_at_the_limit` with the fake query tool built as `duckdb.exe`); the gate's two
  test invocations each with their marker test (`parquet_off`, the Parquet tests).
- Bundle table: initial JS and CSS, and every new and grown chunk (gzip -9), with the change from
  0.12.0 (initial JS by the gate's measure on `main` at the merge; 173,198 B at the final review);
  initial JS within the plan cap, 0.12.0's measure plus 512 B (the spec's final-review amendment 2);
  the gate reports no lazy chunk without a budget.
- Binary table: the release app binary on macOS arm64 against 0.12.0's, measured the same way on
  `main` before the merge (file size only; the binary is never run), the character maps' share
  (P4-S2 M2 measured +957,696 B), `peroun-reader`'s size per target from the release workflow (P4-S2
  M2: 3,200,816 B macOS arm64, 3,347,536 B Linux aarch64), staged by `cargo xtask bundle-prep` and
  named in `tauri.release.conf.json` (P4-S2 E2), and the installer sizes; `app_tree_has_no_parquet`
  on each target.
- Product-name sweep, as in P3-T18: no product or brand name in the app's text, the demo or the new
  documents.
- `docs/verification/plan-4b.md`, in the shape of `plan-8.md`: date, machine, commit range, plan
  link; features, tasks, probe facts, gates, bundle, binary, browser checks and findings; the manual
  checks added; known limits (at least: accept marks and comments last only while the window and the
  tab live; a reject takes a change back to the last commit as a whole, the owner's own edits in it
  included; the query tool loads the whole file for each query and is the owner's program, locked by
  its own settings, not a sandbox; SQL on spreadsheets needs the tool's extension already installed;
  filters are AND only and stop at 5,000,000 rows; the reader's memory is bound by its own allocator
  on macOS and by the system as well on Linux and Windows; the reader's seal stops file writes, new
  descriptors and children on Unix and children on Windows, but it is not an operating-system
  sandbox: on Windows a parser bug in a reader dependency could still write files or connect with
  the owner's rights (the reader sandbox is a Plan 4c row); SQL on `.xls`, `.xlsb` and `.ods` is not
  available; a fifth isolated table closes the oldest reader; pre-scans can refuse honest files with
  forged- looking headers; HTML files reload only on the HTML file's own change or Reload; slides
  draw no charts, diagrams without fallbacks, effects or media; widgets are still, from saved state
  only; PDFs still lack the standard fonts; the Windows preview is a still image and runs the
  system's installed handlers in the reader, or in the system's surrogate process outside the
  reader's job, and a third-party handler may reach the network; files kept in the cloud get no
  preview; the Linux previewer, like the macOS quick preview, may load remote content an HTML file
  names; the Linux previewer is a separate window and only where the desktop has one; a dropped file
  is its own root, so its neighbours do not load; Plan 4c's rows).
- `CONTEXT.md` gains Reader process, Isolated table, Review comment, Accept mark, Reject, Query tool
  and Result table; `docs/architecture.md` the reader process, the table routing and the review
  path; `README.md`'s features the follow-up's.
- `cargo xtask changelog 0.13.0`; delete the fragments it lists; the version; `cargo xtask tasks`;
  P4-S2, P4-T21 to P4-T37 and the umbrella P4-T20 done.
- Commits: `test(P4-T37): cross-lane viewer follow-up tests`, `docs(P4-T37): Plan 4b verification
  and manual checks`, then `chore(P4-T37): release 0.13.0`.
- Push `main`, then `git tag v0.13.0 && git push origin v0.13.0`; watch the release workflow until
  it publishes "Peroun 0.13.0" with `peroun-reader` inside each installer (and as
  `peroun-reader.exe` in the portable Windows archive); then the tap and bucket as
  `docs/publishing.md` says, and the README's download links in a `docs:` commit, pushed.

## Tests

The demo scene keys and the cross-lane tests above; the rest is the checklist.

## Steps

- [ ] Gates on merged `main`; bundle and binary tables.
- [ ] Demo scenes and keys; browser checks with the interactions; one wave of fixes; shots again.
- [ ] The cross-lane tests, green.
- [ ] Verification document, P2-T16 list, `CONTEXT.md`, architecture, README.
- [ ] Carried from the merge, each named in the verification document: the owner's
  `real_query_tool_lockdown` run and the early tab drag (the P2-T16 rows "carried from the
  merge"), and the coverage floor's exemptions of `peroun-test-tools` and `peroun-reader`, whose
  sealed process cannot write a coverage profile, so the second coverage run instruments
  `-p peroun-tables --features peroun-tables/reader` only (the spec's final-review amendments 4
  and 7); the `windows` feature `Win32_System_SystemServices` in `peroun-winproc` (amendment 8);
  the reader's standard error dropped, never copied to the app's (amendment 6).
- [ ] Changelog and version; task statuses; the three commits.
- [ ] Push, tag, release workflow, tap, bucket, README links.
