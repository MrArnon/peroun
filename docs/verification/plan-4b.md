# Plan 4b verification (viewers follow-up, released in 1.0.0)

Released in 1.0.0, not 0.13.0: 0.13.0 was never tagged, and Plan 4b ships with Plan 9 in one
release ([plan-9.md](plan-9.md)), whose verification round runs this plan's checks unchanged. The
gates and measurements are filled in from merged `main`, the release rows from the 1.0.0 release
run.

- Date: 2026-12-28
- Machine: a macOS arm64 machine; Linux in the `cargo xtask linux` container and on
  the hosted runner; the Windows build through `cargo xtask windows-check`, and the Windows-only
  tests on the hosted Windows runner; the demo build in the test browser driver's headless engine,
  with no visible browser and no app window
- Commit range: `v0.11.0..7f82f3f` (the plan's own commits are `git log v0.12.0..7f82f3f`), from
  the design (`00be14a`, on `lane/p4b-design`) through the probe (`lane/p4b-s2`), the interfaces
  (`lane/p4b-0`), lanes A to L, the integration fixes, the final-review fix wave, `main` at 0.12.0
  merged in (`e117f87`) and the verification lanes, merged at `lane/p4b-int` (`c50f6d7`,
  `ab5ca6a`, `68ea5ee`, then `6b4d72e`), then into `main` (`7f82f3f`)
- Plan: [plan-4b-viewers-follow-up.md](../plans/plan-4b-viewers-follow-up.md); spec:
  [viewers follow-up](../specs/2026-12-31-viewers-follow-up.md); tasks P4-S2 and P4-T21 to
  P4-T37 under the umbrella [P4-T20](../tasks/P4-T20-viewers-follow-up.md), with
  [P4-T38](../tasks/P4-T38-viewers-second-follow-up.md) (Plan 4c) holding what is left
- Version: released in 1.0.0, not 0.13.0. The spec planned 0.12.0, on top of 0.11.0; Plan 8b
  released 0.12.0 first, so Plan 4b was to release 0.13.0 on top of `main` at 0.12.0 (the spec's
  final-review amendment 2). The owner then chose one 1.0.0 release with one test round, so
  0.13.0 was never tagged and P9-T16 superseded this plan's release task P4-T37 (Plan 9's
  Decision 1). The lanes were bound by 0.11.0's cap (173,920 B); the merge was measured against
  0.12.0's first chunk plus 512 B, and 1.0.0 against Plan 9's cap.
- Carried into 1.0.0 from this plan's merge (P4-T37's Steps): the owner's
  `real_query_tool_lockdown` run and the early tab drag, as P2-T16 rows; the coverage floor's
  exemptions of `peroun-test-tools` and `peroun-reader`; the `windows` feature
  `Win32_System_SystemServices` in `peroun-winproc`; and the reader's standard error read and
  dropped, never copied to the app's (the final review's amendment 6).
- The owner's rule held throughout: the active window stays where it is. No app binary was run,
  no browser window opened and no `open -a` used; checks that need a real window are rows of
  [P2-T16](../tasks/P2-T16-manual-checks-on-a-real-desktop.md). The real query tool ran only in
  P4-S2 (from release archives under `/tmp`, never installed, with no network) and in the hosted
  runner's probe; the ignored check `real_query_tool_lockdown` was not run here, because running
  a downloaded program was blocked, and is an owner row. Every other test uses synthetic files, the
  fake query tool of `peroun-test-tools` and the real reader built by the gate.

## Features

| Group | Tasks | What the user gets |
| --- | --- | --- |
| Review in the code viewer | P4-T27, T28 | Comments on lines, ranges and removed lines in the file view and both diffs, sent with the lines they name into an open session's message box for the owner to send, or copied; each change accepted (marked reviewed, in the window's memory) or rejected back to the last commit through the editor's write rule, with an undo |
| Filters and SQL on tables | P4-T24, T25, T26 | A filter row with conditions per column type and a text any cell holds, all of which must hold, with sort and find inside the filtered rows, up to 5,000,000 rows; SQL on CSV, TSV, Parquet and (with the tool's extension installed) `.xlsx` through the owner's own query tool, locked to the one file, with a result table cut at 10,000 rows |
| Hostile formats in a reader process | P4-T22, T23 | Parquet, legacy `.xls`, `.xlsb` and `.ods` open as tables again, read by `peroun-reader` under a memory cap and a seal, with "Read in a separate process"; the three workbook formats pre-scanned by Peroun's own readers first; a reader that runs out of memory, crashes or stalls ends and only its view says so |
| HTML with its files | P4-T33 | HTML files show with the stylesheets, images and fonts inside their root, inlined into the sandboxed frame; "Without its files" and "With its files" |
| Slides with their layout | P4-T29, T31 | Decks drawn slide by slide to scale: backgrounds, shapes, text with its styles, pictures, tables and groups; "Slides" and "Outline"; labelled boxes for what is not drawn |
| Notebook widgets and colour | P4-T30, T32 | Widget outputs as still controls from the saved state; tracebacks and stream output in their terminal colours |
| PDF outline and character maps | P4-T34 | An outline panel that moves through the document; text that needs the standard character maps, served from inside the app |
| System previews | P4-T35 | On Windows a still preview the system draws for files of kind `other`; on Linux the header's "Quick preview" opens the desktop's previewer where it is found |
| Drop to open | P4-T36 | Files dropped on a pane open in viewer tabs there, at most 10 a drop, each its own root |

P4-T21 added every interface as types, constants, stubs and slots before the lanes started: the
crates `peroun-reader` (its allocator written whole), `peroun-reader-protocol` and
`peroun-test-tools`; the new commands with their closures; the reader pool, the table routing and
the `TableOps` trait; the four lazy slots and their budgets, `SessionLinksContext` beside the
open-file context, the 16 `--ansi-*` tokens per theme, and one stub test file per lane. It also
moved `workspace/tabDrag.ts` into a lazy chunk of its own (2 KiB).

## Tasks

Blind tests came first for P4-T21 to P4-T36, each from its task file; the lanes then built
against them. Each lane's first test author retired its lane's stub tests.

| Task | Lane | Blind tests | Feature | Fixes in review |
| --- | --- | --- | --- | --- |
| P4-S2 Follow-up probe | 0 | — | `874fedf`, `9602016`, `43be29f`, `bbee74a`, `ffbe186` | — |
| P4-T21 Interfaces and room | 0 | `5fdce42` | `10bc229`, `378460d` | `2cc6600`, `ff4a8ef`, `41b2903`; `26759c1` by the controller |
| P4-T22 The reader program | A | `1782c74` | `f3e7935` | `1dba931`, `fe87761`, `bf031ae` |
| P4-T23 Isolated tables and pre-scans | A | `cd6c17a` | `07a964a`, `02d1743`, `ffa808c` | `d5f4332` |
| P4-T24 Filters in the core | B | `926bba5` | `1a53e54` | `f14bcef`, `1439ff6`, `f07995a` |
| P4-T25 SQL through the query tool | B | `be180f9` | `ccae594` | `a5c1e0e`, `77a0703`, `c3de467` |
| P4-T26 Filters and SQL in the grid | I | `c795c3c` | `c48514b` | `582e159`, `acf0ee2` |
| P4-T27 Reject in the core | C | `b414dd4` | `f9060c3` | `4d89750` |
| P4-T28 Comments, accept and reject | J | `66f368b` | `12a122d` | one, merged with the lane at `1ef9b87` |
| P4-T29 Slide layout in the core | D | `4bd17e9` | `0e4db02` | `5e36753` |
| P4-T30 Notebook widgets and colour in the core | D | `0d85097` | `2598e68` | `06577d1` |
| P4-T31 Slides with layout | E | `59b121f` | `1c8f8ee` | `153a4ae` |
| P4-T32 Notebook widgets and coloured tracebacks | F | `2122799` | `c417824` | — |
| P4-T33 HTML with its files | G | `74f2d1f` | `bb2068c` | `ce63cfe` |
| P4-T34 PDF outline and character maps | H | `8269a92` | `dbf56da`, `c8319dc` | `6653a7e` |
| P4-T35 System previews on Windows and Linux | K | `b6ec7d5` | `98e0b7e`, `5d55d0b` | — |
| P4-T36 Drop to open | L | `e3ce7c0` | `343609d` | `446127d`, `3dabeee` |
| P4-T37 Verification and 0.13.0 (superseded by P9-T16) | — | the cross-lane tests and the scene keys | the integration fixes, the final-review fix wave, the scenes and visual fixes, this record | — |

The lanes merged into `lane/p4b-int`: A `2a35cef` (P4-T22) and `d7aa527` (P4-T23), B `b1f1083`
(P4-T24) and `4920975` (P4-T25), C `aa6def3`, D `f4549ce`, E `8fb1168`, F `ebd27f3`,
G `995430f`, H `4550133`, I `4a2eed6`, J `1ef9b87`, K `a817746` (branched from lane A's reviewed
P4-T23), L `123e4bf`. Lanes A and B stopped after their first task at the first integration, and
ran P4-T23 and P4-T25 from `lane/p4b-int` after it, with lane K after P4-T23. The integration
fixes, each a ruling: `de23ac0`, `729a8f1`, `bbcb9ce`, `cfe391f`, `8283df2`, `a0644a5`,
`bf993b6`. P4-T20 is the umbrella: the spec, plan and tasks (`00be14a`) and the design review
rounds (`8661080`, `bd46a2f`, `835ab4b`).

## Probe facts

P4-S2 ran before any lane, on macOS and in the Linux container with no network, with the query
tool from release archives under `/tmp`, headless browsers driven from a script, and a ci-only
probe crate for the hosted runners ([spike S10](../spikes/s10-viewers-follow-up-probe.md)). Its
rulings, in short:

1. M1: the gate's own encoder measures 0.11.0's first chunk at 173,408 B, not the spec's
   173,191 B, so the lanes' cap is 173,920 B. The planned initial graph adds 345 B (251 B for
   the session links, 94 B for a minimal pane drop target), with no room move needed; every
   planned budget stands, and no chunk appears that the budgets do not name.
2. M1: `sendToSession` and `reviewSessions` live on `SessionLinksContext` beside `OpenFile`, since
   an `OpenFile` with members broke every test that passes a mock opener; `agentBusy` is the
   workspace's existing prop.
3. M2: the reader is 3,200,816 B on macOS arm64 and 3,347,536 B on Linux aarch64 (the runner:
   2,884,840 B on Linux x64); the 168 character maps pack to 951,011 B and grow the app by
   957,696 B (+6.1 %), not the 1.5 MB the spec estimated.
4. E1: with the capped allocator as it came, a refused allocation aborts and the macOS crash
   reporter writes a report into the home folder, so the reader's own `alloc::Bounded` exits
   with status 86 instead, and nothing in the reader aborts. One case before the ruling left a
   report in the owner's home, for the owner to delete.
5. E1: 1 GiB of heap ends every bomb in under 0.2 s and leaves the honest fixtures room (each
   under 16 MiB); Linux enforces the 4 GiB address-space limit and macOS refuses it at any value.
6. E1: the seal fills every descriptor hole with `/dev/null` before it sets the file-size and
   descriptor limits (without the fill a file and a socket could open), and on Linux adds the
   process limit and no new privileges. What it cannot stop is stated: macOS can still start a
   program with inherited standard streams, the process limit does not bind root, and code
   running through a memory-safety bug can free a slot and reuse it.
7. E1: positional Parquet reads behind a buffer read sealed faster than Plan 4's reader unsealed.
8. E2: the reader ships as the key helpers do, through `tauri.release.conf.json` and
   `cargo xtask bundle-prep`, in a cargo invocation of its own; the gate builds it and names it in
   `PEROUN_READER`.
9. E3: the query tool's floor is 1.2.0, the first release with `.safe_mode` (1.1.3 stops at it,
   failing closed); the prelude's order is the one that locks 1.2 to 2.0; spreadsheets load with
   `ignore_errors = true`; the result parser follows the measured shapes. No tool run reached the
   network.
10. E4: the PDF library's `BinaryDataFactory` option takes the map reader; map names are file
    stems, and an answer starting with `<` (the resolver's fallback page) is refused.
11. E5: the HTML inliner reads references as written and tokenizes stylesheets with their
    escapes decoded; the frame's CSP blocked all 30 forms when they were left as written.
12. E6: the layout model's rules, and a `rowSpan` for table cells with a cell for every grid
    column.
13. E7: the widget state facts are the fixtures'.
14. E8: the Linux previewer check lists the bus's names only when a session bus is set, which
    starts nothing; the file URI is percent-encoded. On Windows the image factory needs only
    `SystemRoot`.
15. E9: a run that removes or adds nothing starts at the count of lines before it, as git counts.
16. E11: the review text writes ranges as `@path#L12-14` and `@path#L30`, as the agent's
    documentation does.
17. E10: four rows needed a real window and went to P2-T16; they are now part of its one
    "Viewers follow-up (1.0.0)" list.
18. The hosted runner: the shell draws a thumbnail with `SystemRoot` alone and with an empty
    environment; under a 256 MiB job limit a child committing 512 MiB ends after about 240 MiB;
    the active-process limit 1 is set without error; of the three cloud-placeholder attributes
    only the offline one can be set in a test, so the tests use it and the code checks all three;
    the 2.0.1 tool's checksum matches and its lock refused the probe's own file write.

## Gates

| Check | Commit | Result |
| --- | --- | --- |
| `cargo xtask check` (macOS) | `6b4d72e` | Pass in 587.2 s (load 9 to 12 from other work): nextest 2,049 passed, 53 skipped, then 166 passed; Vitest 518 files, 1,833 tests; sidecar 452 passed, 6 skipped; coverage floors met (`app/src-tauri` 82.4 %, `peroun-tables` 89.6 %, `peroun-reader-protocol` 96.2 %; `peroun-reader` has no coverage data and is not gated, `peroun-test-tools` is reported, not gated) |
| The gate's two test invocations | `6b4d72e` | Pass: `--workspace --exclude peroun-reader` runs its marker `parquet_off` (2 tests) among its 2,049; `-p peroun-reader -p peroun-tables` runs 166, with the Parquet tests (`parquet` 5, `parquet_bombs` 12, `parquet_group_bounds` 4, `parquet_handle` 1, `parquet_hostile` 6) and 30 of the reader's own; the second coverage run instruments `-p peroun-tables --features peroun-tables/reader` only |
| `cargo xtask linux` | `6b4d72e` | Not passed. Run 1 (2,340 s, cold): nextest 2,047 passed, 53 skipped, then 167 passed; Vitest and the sidecar tests passed; Rust coverage floors met (`app/src-tauri` 82.5 %, `peroun-tables` 89.6 %); the sidecar's coverage run failed `stop_closes_input_then_terms_then_kills` (the SIGKILL step measured 1,747 ms, floor 1,900). Run 2 (734 s): nextest passed again; the sidecar's test run failed the same test (the SIGTERM step 781 ms, floor 900). Alone in the container it fails 1 run in 5 (1,797 ms) and passes 3 of 3 on macOS. The container's wall clock is being corrected: over a 1 s timer `Date.now()` fell behind the monotonic clock by up to 224.9 ms, and the test measures with `Date.now()` while the stop steps wait on timers. The sidecar is unchanged since 0.12.0, whose Linux run passed; no code was changed. On Plan 9's integration, which holds this plan, the Linux gate passed with that test among the sidecar's (`2baa3a4` with `a571d9c`, run 5 in [plan-9.md](plan-9.md)) |
| `cargo xtask windows-check` | `6b4d72e` | Pass, 3 s (warm) |
| Hosted CI, Windows-only tests | `26bf67d`, `cbf08b1`, `8a70fb2`, `2baa3a4` | Pass: the hosted Windows job (`cargo xtask check` on `windows-latest`), whose test run holds `job_limits_memory_on_windows`, `job_limits_processes_on_windows`, `job_limits_are_read_back`, `verbatim_paths_are_plain_for_the_tool`, `readers_start_clean`, `pool_readers_run_in_a_limited_job`, `windows_preview_runs_in_the_reader`, `cloud_files_get_no_preview`, `windows_preview_end_to_end`, and the query tool's Windows kill path in `queries_stop_at_the_limit` with the fake tool built as `duckdb.exe`, passed on `main` after this plan's merge (`26bf67d`) and on Plan 9's integration (`cbf08b1`, `8a70fb2`, `2baa3a4`). The job logs need a sign-in, so the per-test lines were not read |
| Hosted CI, Linux, Windows and macOS | `26bf67d`, `cbf08b1`, `8a70fb2`, `2baa3a4` | Pass on all three on Plan 9's integration (`cbf08b1`, `8a70fb2`, `2baa3a4`), which holds this plan; on `26bf67d` Linux and Windows passed and the macOS job never started ("not acquired by a hosted runner"). The runs before it, on this plan's integration and fix branches (`bf993b6` to `50f71cb`), had failed jobs; `26bf67d` is the first with Linux and Windows passing |
| Private-word `references` | `6b4d72e`, `2baa3a4` | The gate's `references` step passed on `6b4d72e` (addresses and home folders; `PEROUN_PRIVATE_WORDS` not set). With a list of nine of the maintainer's private names set for the run and removed after it, the step passed on `2baa3a4` (Plan 9's integration, holding this plan): no finding |
| Product-name sweep of lines added since 0.12.0 | `6b4d72e` | Pass: the hits in app text, the demo and the new documents are identifiers in code style (the query tool's program and extension names, the desktop previewer's bus names, the character maps' collection names, media types, the window events' names) |

## Bundle and binary

| Part | Budget | 0.12.0 | Plan 4b on `main` (`7f82f3f`) |
| --- | --- | --- | --- |
| Initial JavaScript, gzip -9 | plan cap: 0.12.0's measure on `main` at the merge plus 512 B | 173,198 B (cap 173,710 B) | 173,416 B (+218 B, within the cap) |
| Initial CSS, gzip -9 | none | 9,597 B | 9,964 B (+367 B) |
| `ReviewParts` / `SqlBar` / `SlideView` / `SystemPreview` | 6 / 3 / 8 / 3 KiB (new) | — | 3,645 / 914 / 3,000 / 858 B; their CSS 631 / — / 630 / 242 B |
| `webview` (the drop target's) / `tabDrag` | 2 / 2 KiB (new) | — | 1,167 / 1,421 B |
| `CodeView` / `TableView` / `HtmlView` / `PptxView` | 18 / 13 / 6 / 5 KiB (from 14 / 10 / 2 / 4) | 5,367 / 4,847 / 599 / 1,294 B | 8,967 / 7,993 / 5,014 / 1,841 B; CSS of the first three 1,433 / 782 / 323 B → 1,726 / 1,193 / 458 B |
| `NotebookView` / `PdfView` / `ViewerView` / `SettingsView` / `ImageView` | 10 / 11 / 7 / 4 / 5 KiB (from 6 / 8 / 6 / 3 / 4) | 1,581 / 4,295 / 4,709 / 2,907 / 2,134 B | 3,211 / 6,097 / 4,876 / 3,256 / 2,150 B; CSS of the first two 541 / 931 B → 1,027 / 1,262 B |
| Other changed or new chunks | their budgets | `library` 898 B, `editorShared` 1,074 + 546 B, `dropping` 1,431 B | `library` 1,133 B (of 2 KiB), `editorShared` 1,361 + 543 B (of 6 KiB), a new 509 B `viewerShared` part (of 8 KiB), `dropping` 463 B (its gestures moved to `tabDrag`); every other chunk within 16 B, the chunk-name hashes it holds |
| `target/release/peroun` (macOS arm64) | none | 16,030,032 B, built from 0.12.0's release commit (`eb5e0c0`) | 17,715,456 B (+1,685,424 B, +10.5 %) on `7f82f3f`; the 168 character maps are 1,167,747 B raw and 951,138 B as brotli -q 9 per file, matching P4-S2's 951,011 B packed and 957,696 B app growth |
| `peroun-reader`, per target from the release workflow | none | — | 2,785,536 B macOS arm64, `cargo build --release -p peroun-reader` on `7f82f3f`; released: 2,787,472 B macOS arm64 (in the aarch64 `.dmg`), 2,954,328 B Linux x64 and 3,327,688 B Linux arm64 (in the `.deb` files), 3,250,176 B `peroun-reader.exe` in the portable Windows archive, all from the published v1.0.0 files (P4-S2 M2: 3,200,816 B macOS arm64, 3,347,536 B Linux aarch64; the runner: 2,884,840 B Linux x64) |
| Installers, per target | none | The v0.12.0 release's files: `.dmg` 10,092,994 B (aarch64), 10,801,690 B (x64); `.deb` 12,608,928 B (arm64), 13,040,202 B (amd64); `.rpm` 12,616,739 B (aarch64), 13,044,127 B (x86_64); `.AppImage` 88,189,448 B (aarch64), 90,561,016 B (amd64); Windows `-setup.exe` 8,227,857 B, `.msi` 11,894,784 B, portable `.zip` 11,983,463 B | `.dmg` 12,852,267 B (aarch64), 13,766,171 B (x64); `.deb` 15,586,510 B (arm64), 16,090,520 B (amd64); `.rpm` 15,596,503 B (aarch64), 16,096,947 B (x86_64); `.AppImage` 90,937,864 B (aarch64), 93,415,928 B (amd64); Windows `-setup.exe` 10,606,210 B, `.msi` 14,835,712 B, portable `.zip` 14,982,062 B (the published v1.0.0 files) |
| `app_tree_has_no_parquet`, per target | — | — | Holds on `7f82f3f` for `aarch64-apple-darwin`, `x86_64-apple-darwin`, `aarch64-unknown-linux-gnu`, `x86_64-unknown-linux-gnu` and `x86_64-pc-windows-msvc` (`cargo tree -p peroun -e features --target <triple>`: no `parquet`, no `peroun-reader`, no `peroun-tables` feature `parquet` or `reader`); the gate's `app_tree_has_no_parquet` test passed; the release workflow runs no check of its own (`release.yml` has no tree step), so the gate's test is the check |

The bundle sizes are gzip -9 of the files `vite build app/ui` writes when run from the repository
root, as the gate runs it (0.12.0 on `e0c840e`, Plan 4b on `7f82f3f`, the same bytes as the gate's
build on `6b4d72e`); the gate's own encoder prints the initial chunk as 169.5 KB of 170 KB. The
binary is built with `cargo build --release -p peroun --features tauri/custom-protocol` after the
UI build (161 s with the reader), and only its file size is read. The gate reports no lazy chunk
without a budget.

## Browser checks

On the demo build served on `127.0.0.1`, headlessly in the test browser driver: the eleven new
scenes (`review-comments`, `review-diff`, `table-filters`, `table-sql`, `table-isolated`,
`html-files`, `slides-layout`, `notebook-widgets`, `pdf-outline`, `system-preview`, `pane-drop`)
plus `chat`, `settings` and `editor`, light and dark, at 1280×800, 900×700 and 1280×1200, with
synthetic names served by the demo's mocked core.

- 84 of 84 loads pass, before the fixes and after them: no page scroll, nothing past its box (in `review-comments`,
  `table-filters` and `slides-layout` too), no text cut, no console errors.
- Fresh loads fetch none of `ReviewParts`, `SqlBar`, `SlideView` or `SystemPreview`: true for
  `empty`, `chat`, `settings` and `editor` (12, 20, 28 and 32 requests, the `webview` slot the only
  new chunk); each part loads once its scene opens it.
- No request leaves the app's origin with each new scene open, nor while Add comment, Send to
  session, Accept and Reject in `review-comments`, typing a filter in `table-filters`, Run in
  `table-sql`, "Without its files" in `html-files`, Outline items in `pdf-outline`, and Slides and
  Outline in `slides-layout`: none, in the scenes' loads and the 10 interactions; no console errors.
  The 15 refusals logged are the HTML page's three missing stylesheets and images refused by the
  preview frame's policy, so no request is made.
- Fixed in one wave and shot again (`lane/p4b-v-demo`): row buttons in a wrapped side-by-side row
  no longer stretch to the row's height, and the table's Filter and SQL toggles show when they are
  on (`0a85e12`, with a test of both); the `pdf-outline` scene opens a synthetic three-page
  handbook with text, a nested outline item, a named destination and a fake link (`7acb22d`); the
  demo tables' rows vary without repeats, unsigned (`d3904cd`, with a test); the `review-diff`
  scene scrolls back to the change it rejects, so it ends in a short window too (`4af9362`; 0 of
  26 probe loads failed after it).

## Cross-lane tests

`app/src-tauri/tests/follow_up_end_to_end.rs` checks what no single lane could, with temporary
folders, the real `peroun-reader` through `PEROUN_READER` (built by `cargo xtask check`), the fake
query tool of `peroun-test-tools` and a test repository made with git. Results: the four that run
off Windows pass in the gate on macOS (`6b4d72e`) and Linux; `windows_preview_end_to_end`
compiles for Windows and runs only on the hosted runner, where its job passed (`26bf67d`, `cbf08b1`,
`8a70fb2`, `2baa3a4`).

- `isolated_tables_filter_end_to_end`: an `.ods` fixture opened through `table_open`'s function,
  filtered through `TableState::filter` (lane B's filter inside lane A's reader), sorted and
  found.
- `isolated_parquet_queries_end_to_end`: a Parquet fixture's `TableSource` gives the
  `read_parquet` prelude to the fake tool, and its result table pages.
- `reject_then_undo_end_to_end`: a file of three changes; `git_file_diff_full`'s one hunk carries
  three `changes` (lane C's, through the host's hunks); the second's `ChangeRef` feeds
  `change_revert_with`; the file loses that change only; `editor_save_with` of `before` restores
  it byte for byte.
- `dropped_file_opens_end_to_end`: `DropLog::record` as the window event records it, then
  `open_dropped_with`, then `viewer_text` on the answered id.
- `windows_preview_end_to_end` (`#[cfg(windows)]`, the hosted Windows runner):
  `system_preview_with` through the real reader on a synthetic `.png`.

## Final review

Five reviewers (security, core, UI, spec, platform) on `4920975`: four "Ready with fixes" and
platform "Not ready", with no Critical, 13 Important and 21 Minor; three findings were named by
two reviewers each (the shell's icon fallback, the Windows-only preview chunk, `PEROUN_READER` in
release builds). They were fixed in one wave in three areas, core (`1d09726`, `cf261df`,
`1802981`, `f1b9f05`, `1cb913a`, merged at `62de128`), UI (`f8bdd18`, `b275c0e`, `96a1d17`,
`6cb2b61`, `ee166eb`, `d3e48cd`, `7299910`, merged at `5a50da4`) and documents (`fca4ff3`,
`aa5917f`, `007ef22`, `8ebc443`, `3c56346`, `c2c8863`, `987e6e1`, `146f053`, `c34834b`, merged
at `c2948f7`), each re-reviewed with no Critical or Important left. The controller's rulings
then dropped the reader's standard error (`42b8d63`), recorded the stderr, coverage and feature
rulings (`ccb7975`), gave the drop target's webview chunk its budget (`646ea7e`), merged `main`
at 0.12.0 (`e117f87`) and fixed the gate test that reads the coverage step (`df9f001`,
`a28e38f`).

- Important, fixed: the Windows preview refuses shell links and shortcuts by name and by the
  shell's link attribute, and asks for a thumbnail only, never a type's icon, so a file with no
  handler says so; the gate reads coloured `cargo nextest list` and `cargo tree` output, which
  had made the Parquet marker check fail on every hosted runner and `app_tree_has_no_parquet`
  check nothing in release builds; the sealed reader is kept out of the instrumented coverage
  run, where it was killed writing its profile; the dark theme's "The lines changed" note, the
  selected line range and the ANSI colours on the error background reach their contrast; the
  `SystemPreview` chunk loads only on Windows; the release was then to be 0.13.0 (it became
  1.0.0); P4-T38's Scope gains the
  items the merge moved; the carried owner checks are P2-T16 rows.
- Minor, fixed: the host refuses a preview past 16 MiB; `PEROUN_READER` is read only in debug
  builds; the reader's job ends it on an unhandled exception; a one-shot preview has its own place
  and evicts no table; a reopened reader filters before it sorts; eviction kills a busy reader at
  once instead of waiting for its request; the Linux previewer check reads its output while it
  waits; slides show a loading status; the table's live regions stay in the tree; focus returns to
  the line when a comment box closes and stays on the preview while it is drawn; the discard
  dialog is named by its question; the changelog fragments' bullets; the drop wording, the
  task statuses, the runner's results and the inline filter in the documents; a stale comment.
- Ruled instead: the sheet parse before the seal for `.xls`, `.xlsb` and `.ods` moves to P4-T38
  (it needs the open split in two); the reader's standard error is dropped, not kept, so the spec
  changed (amendment 6).
- Left as Minor, noted in the re-reviews: a busy preview button does not look disabled; the table's
  live status repeats the format line on each filter; no runner test shows that a type with a
  thumbnail handler still draws; saved searches and other shell-folder types are not refused by
  name (links among them are refused by their attribute). The plan's shared-files paragraph and
  the spec's Constraints, which still described the sibling plans as releasing after this one, were
  corrected at `6b4d72e`.

## Rulings

Made by the controller while the lanes ran and merged, under the owner's delegation; the binding
ones:

- The hosted runner kept every Windows default: `READER_WINDOWS_ENV` `["SystemRoot"]`, the job's
  memory limit and `READER_JOB_MAX`, the active-process limit 1, and cloud placeholders tested by
  the offline attribute only.
- P4-T21's new TypeScript fields stay optional, read with their defaults; its edits to existing
  tests and budgets, and its three commits, stand; `guards.ts` keeps its exports; the image
  preview slot mounts for both failure states; a tab drag before the gesture chunk loads is
  ignored (a P2-T16 row); `peroun-test-tools` is exempt from the coverage floor.
- Lane stub tests were retired by each lane's first test author, in its own `test` commit;
  mechanics-only fixes to blind tests (imports, names, shapes, casts, `cfg` gates, lints) were
  allowed where a test contradicted P4-T21's interfaces. What a test asserts never changed.
- At integration: the isolated table is built with `Table::from_reader`; a filter in a sealed
  reader runs inline, and wherever a worker thread cannot start (spec amendment 3); a column of
  mixed text and numbers is `Text`, as Plan 4 shipped; config hunks carry their `changes`; a drop
  narrows the grant to the file itself while Open File… keeps its folder grant, narrowed in Plan
  4c (spec amendment 1); the reader's extra seal test is in P4-T22's list; the PDF options test
  follows the map reader.
- P4-T25's `real_query_tool_lockdown` was not run, since running a downloaded program was
  blocked, and was not worked around: it is an owner row with its exact command. Isolated
  formats are routed by extension, and routing by detected bytes moves to P4-T38; a lane edit of
  `zip_guard.rs` with no behaviour change stands.
- After the final review: 0.13.0 on top of 0.12.0 (amendment 2), later folded into 1.0.0; every
  Important and the small Minors fixed in one wave, the larger ones moved to P4-T38; `peroun-reader`
  exempt from the coverage floor, its tests still run in nextest (amendment 7);
  `Win32_System_SystemServices` for the link check (amendment 8); the spec's "The system has no
  preview for this file" wins over the task's thumbnail flag (amendment 5); the reader's standard
  error read and dropped (amendment 6); the slots test sets the platform first; the drop target's
  `webview` chunk gets 2 KiB (amendment 9); the gate test reads `check.rs` and `llvm_cov.rs`
  together.

## Manual checks added

One "Viewers follow-up (1.0.0)" list, the first part of the "Release 1.0 (1.0.0)" list in
[P2-T16](../tasks/P2-T16-manual-checks-on-a-real-desktop.md), in that file's form, for macOS,
Windows and Linux in a release build with the owner's own files and sessions, read-only rows
first: comments from a real diff sent into a real session's message box, then sent by hand; a
reject and its undo on a file the agent just wrote; a filter and a query on a large CSV with the
owner's installed query tool, and the "No query tool found" state without it; choosing the tool
in Settings with the system's dialog; the real tool's lockdown run on macOS, with its exact
command (carried from the merge); a Parquet, an `.xls`, an `.xlsb` and an `.ods` file of the
owner's; an HTML page with its stylesheet and images; a real deck as slides; a notebook with
widgets and a coloured traceback; a PDF with an outline and one with Japanese text; the Windows
still preview of a word-processor document, a deck, a PDF and a video; the Linux previewer on a
desktop that has it; dropping files from the system's file manager on a pane and on a message
box; an early tab drag (carried from the merge); and About Peroun shows 1.0.0, once at the end
of the combined list. P4-S2's four E10 rows and the two rows carried from the merge are part of
this list, not repeated beside it.

## Known limits

- Accept marks last while the window does, and comments while their tab does; neither is kept
  across a restart.
- A reject takes a change back to the last commit as a whole, the owner's own edits in it
  included. It refuses new, untracked and binary files and files with mixed line ends.
- The query tool loads the whole file for each query. It is the owner's program, locked by its
  own settings (no extension downloads, no file access after the load, the configuration
  locked), not a sandbox.
- SQL on `.xlsx` and `.xlsm` needs the tool's spreadsheet extension already installed; SQL on
  `.xls`, `.xlsb` and `.ods` is not available.
- Filters are AND only and stop at 5,000,000 rows; a table read in the reader filters inline and
  shows no "Filtering…" progress line.
- The reader's memory is bound by its own allocator on macOS, and by the system as well on Linux
  (address space) and Windows (the job).
- The reader's seal stops file writes and new descriptors on Unix, and new programs on Linux and
  Windows, but it is not an operating-system sandbox: on macOS a reader can still start a program
  with its standard streams, on every Unix code running through a memory-safety bug can close a
  descriptor and reuse its slot, and on Windows a parser bug in a reader dependency could still
  write files or connect with the owner's rights. The reader sandbox is a Plan 4c row.
- An `.xls`, `.xlsb` or `.ods` workbook is parsed before the seal (moved to P4-T38); only
  Parquet is sealed before its library reads anything.
- A fifth isolated table closes the oldest reader; a Windows preview has a place of its own, one
  at a time.
- Isolated formats are chosen by extension: a misnamed Parquet, `.xls`, `.xlsb` or `.ods` file
  opens in the app and answers "not supported" (routing by bytes is in P4-T38).
- Pre-scans can refuse honest files with forged-looking headers.
- The reader's standard error is dropped, so a reader that breaks leaves less detail.
- HTML files reload only on the HTML file's own change or Reload, not when a stylesheet or image
  beside it changes.
- Slides draw no charts, diagrams without fallbacks, effects or media; fonts the system lacks
  fall back to its sans-serif.
- Widgets are still, drawn from saved state only.
- PDFs still lack the standard fonts; system fonts stand in.
- The Windows preview is a still image, thumbnails only, and runs the system's installed handlers
  in the reader, or in the system's surrogate process outside the reader's job; a third-party
  handler may reach the network. Types without a thumbnail handler, shell links and shortcuts get
  no preview.
- Files kept in the cloud get no preview.
- The Linux previewer, like the macOS quick preview, may load remote content an HTML file names.
- The Linux previewer is a separate window and only where the desktop has one; one that is
  neither running nor activatable at launch is found on the next run.
- A dropped file is its own root, so its neighbours (an HTML file's stylesheets, a Markdown
  file's images) do not load; Open File… keeps its folder grant until Plan 4c narrows it.
- A tab drag started before the gesture chunk loads is ignored.
- A development build finds the reader only through `PEROUN_READER` or once
  `cargo build -p peroun-reader` has run; a release build never reads `PEROUN_READER`.
- The coverage floor counts neither `peroun-reader` (a sealed reader cannot write its profile)
  nor `peroun-test-tools`.
- Plan 4c's rows: live widgets and script outputs, the slide shapes left out, the PDF standard
  fonts, an interactive preview pane on Windows, an in-pane preview on Linux, SQL on `.xlsx`
  without the extension and on `.xls`, `.xlsb` and `.ods`, and an operating-system sandbox for
  the reader ([P4-T38](../tasks/P4-T38-viewers-second-follow-up.md)).

## Release

| Step | Result |
| --- | --- |
| Dry run on `release-dry/1.0.0` | Pass; see [plan-9.md](plan-9.md#release) |
| Release workflow publishes "Peroun 1.0.0" on `release/1.0.0` (tag `v1.0.0`), as a pre-release and not the latest, with `peroun-reader` in each installer and `peroun-reader.exe` in the portable Windows archive | Published as a pre-release, not the latest; see [plan-9.md](plan-9.md#release) |
| Attestations | The API lists one build provenance attestation for the aarch64 `.dmg`'s digest |
| The tap, the bucket and the README's download links | Stay on 0.12.0 until the owner merges `release/1.0.0` (the release rule); the owner's steps are in [plan-9.md](plan-9.md#the-owners-steps-after-the-merge) |

## Open: maintainer

- The P2-T16 "Viewers follow-up (1.0.0)" rows on a real desktop, on each system, the real query
  tool's lockdown run among them.
- The crash report the probe's first macOS case left under `~/Library/Logs/DiagnosticReports/`
  (`peroun-reader-2026-12-28-011105.ips`), to delete.
- What is left (P4-T38, Plan 4c): the rows above, Open File… narrowed to the picked file, routing
  isolated tables by their bytes and the sheet parse moved after the seal, as the owner asks after
  using 1.0.0.
