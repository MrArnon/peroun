# Plan 9 verification (1.0.0 release)

The gates, measurements and browser checks are filled in from `lane/p9-int`, the release rows
from the dry run, the tag and the release workflow.

- Date: 2026-12-28 to 2026-12-29
- Machine: a macOS arm64 machine; Linux in the `cargo xtask linux` container and on the hosted
  runner; the Windows build through `cargo xtask windows-check`, and the Windows-only tests on the
  hosted Windows runner; the demo build in the test browser driver's headless engine, served with
  the framework's served page policy, with no visible browser and no app window
- Commit range: `v0.12.0..v1.0.0`, holding Plan 4b (merged into `main` at `7f82f3f`, gates
  recorded at `0715d3f`) and Plan 9 (its own commits are `git log 26bf67d..v1.0.0`), from the
  design (`71f8e47`, on `lane/p9-design`, with its review rounds `b01774b` and `c8e5dc8`) through
  the probe (`lane/p9-s1`), the interfaces (`lane/p9-0`), lanes A to F, the final-review fix wave
  (`lane/p9-fx-core`, `lane/p9-fx-ui`) and the verification lanes, merged at `lane/p9-int`
  (`2baa3a4`, where the gates below ran); the Linux gate fix `a571d9c` (merged `55f3abb`), the release
  commit `2e95af7` and the control config fix `dd22055`, tagged `v1.0.0` on `release/1.0.0`
- Plan: [plan-9-release-1-0.md](../plans/plan-9-release-1-0.md); spec:
  [release 1.0](../specs/2027-01-04-release-1-0.md); tasks P9-S1 and P9-T02 to P9-T16 under the
  umbrella [P9-T01](../tasks/P9-T01-release-1-0.md), with
  [P9-T17](../tasks/P9-T17-after-1-0.md) holding what comes after 1.0.0
- Version: 1.0.0, on top of 0.12.0, unsigned. Plan 4b's work, verified and never tagged as
  0.13.0, ships in it ([plan-4b.md](plan-4b.md)); its checks run unchanged in this round beside
  Plan 9's, and P9-T16 supersedes P4-T37.
- The release rule (the owner's, binding): v1.0.0 is tagged on the remote branch `release/1.0.0`
  and published by the release workflow as a pre-release that is not the latest; the remote
  `main`, the tap, the bucket and the README's download links and install commands stay on 0.12.0
  until the owner merges.
- The owner's rule held throughout: the active window stays where it is. No app binary was run,
  no browser window opened and no `open -a` used; checks that need a real window are rows of
  [P2-T16](../tasks/P2-T16-manual-checks-on-a-real-desktop.md). The agent program ran only in
  P9-S1, with a temporary home and config folder, a made-up key and the local fake model service;
  every other test uses synthetic files, fake agents, a fake chooser and a fake notifier, and no
  test shows a notification or a dialog.

## Features

The owner's eight asks and seven bugs from a day on 0.12.0, each bug fixed at the cause the spec's
Research found.

| Group | Tasks | What the user gets |
| --- | --- | --- |
| Options before the first turn | P9-T03 | In a new session the mode, model and effort pills show and change at once ("Default", the agent's last known models); picks made before the agent answers apply when it does, before a message sent meanwhile; "Starting the agent…" after a second |
| The message box | P9-T04 | Slash commands found by any part of their names, prefix matches first, "and N more" past 50; one toolbar row at any width, long pill values cut with an ellipsis; a "Context 23%" label on the context line |
| Tool rows and tasks | P9-T05, T06 | Every tool call folded, file changes included, with "+12 −3" or "12 lines" in the row; a tasks bar above the message box with chips for running subagents, shell commands, workflows and monitors, live times and "N finished" |
| Editor, search and controls | P9-T07, T08 | The editor's own find and replace bar in the app's look; a one-line "Files to include" field with an example placeholder; every bare button, field and select in the app's border and shape |
| Files that show | P9-T09, T12, T13 | Styles made at run time apply again (editor, find bar, tasks panel, documents, terminal, HTML previews); a file of a nested repository compared with its own repository, a new file shown as itself with "Not committed yet", and nested repositories marked from their own status in the tree |
| Panes and tree drags | P9-T10, T11 | The line between two panes drags or moves with the keys to resize them, sizes kept with the layout; files and folders dragged from the tree attach to a message box (Shift: an `@` mention) or open on a pane |
| Files from outside and Open with | P9-T13, T14 | Files from the file manager's "Open with" and the command line open in Peroun's viewer, first and second launch, and Peroun never becomes a type's default; a right-click on a chat link, the tree's menu and the viewer header open a file in Peroun, in the default app or with a chosen app (macOS and Windows) |
| Notifications | P9-T15 | Notifications by default only while Peroun is not in front; "Also notify while Peroun is in front", off by default, with an in-window notice; a test that counts down five seconds |

P9-T02 added every interface before the lanes started: the window calls through `invoke`
(`ui/windowCalls.ts`, which took the framework's window module out of the first chunk), the notice
signal and the limits files; the sidecar's task fields, held-option events and queued answers; the
core commands, the outside log and their stubs; the UI stubs, wires and budgets; and the composer,
tool card and pane rules moved out of `App.css` into files their lanes own.

## Tasks

Blind tests came first for P9-T02 to P9-T15, each from its task file, merged before the lanes
built against them; each lane's first implementer retired its lane's stub tests.

| Task | Lane | Blind tests | Feature | Fixes in review |
| --- | --- | --- | --- | --- |
| P9-S1 Release 1.0 probe | 0 | — | `a5d21f6`, `526c99e`, `2c705b4` | — |
| P9-T02 Interfaces and room | 0 | `eb11437` (merged `5612770`) | `eb209e0`, `ec21ed2`, `d8428ed`, `dccd3ce`, `5f6dc60` | `efddc32`, `813da50`, `b9e7e17`; `dc201df` at integration |
| P9-T03 The agent's options before the first turn | A | `14796a2` (merged `aea6caf`, stubs retired `834529f`) | `a80fb4f`, `8d23f96` | — |
| P9-T04 The message box's row, slash commands and the context line | A | `9a17f48` (merged `99bec89`) | `25821b4`, `eab1851` | — |
| P9-T05 Tool details folded | B | `88fc95f` (merged `8e00ed0`, stubs retired `adbe5a8`) | `521b944` | `881fbb6` (the blind test's lazy-load edit) |
| P9-T06 The background tasks bar | B | `8bccb92` (merged `6777617`) | `cefd89a`, `095c648` | — |
| P9-T07 The editor's find bar | C | `d6e08db` (merged `6089a86`, stubs retired `43901cd`) | `9dfba15` | — |
| P9-T08 The search field, controls and the transcript buttons | C | `bc7639f` (merged `fe9d162`) | `34cf80e` | — |
| P9-T09 A file's own repository and new files | C | `35d7801` (merged `d0d176b`) | `7cc0f92` | `040eab2` |
| P9-T10 Resizable panes | D | `218c379` (merged `715a4c5`, stubs retired `7326d55`) | `a543b06` | — |
| P9-T11 Drag from the file tree | D | `168a715` (merged `99641a2`) | `4729823` | `6f1435f` (the test harness) |
| P9-T12 Nested repositories in the tree | D | `a9ef889` (merged `30787db`) | `85ed26e` | — |
| P9-T13 The page policy, declared types and files from outside | E | `13f20cf` (merged `7a75ae2`, stubs retired `3a784da`) | `8a559af` | `5ba671a2fc02b8da5584f3de7449b0825efb4c4c`, `cae980c`, `acf2dd3`, `265f6a0` |
| P9-T14 Open with | E | `670fc76` (merged `cfaeace`) | `d1b2699`, `290b5f5` | `d46068a`, `47b4acd` |
| P9-T15 Notifications | F | `c79e920` (merged `730aa54`, stubs retired `ee9a365`) | `c2d7570` | `170a545`; `7ed85b7` at integration |
| P9-T16 Verification and 1.0.0 | — | the cross-lane tests (`92b03c3`) and the two release workflow tests (`9394d6c`, with the workflow's change; merged `c75ab3d`) | the final-review fix wave (merged `09c7ad1`, `8a70fb2`); the demo scenes (`22a0500`, `0b493e7`, `a1d49a4`), the README screenshots (`f380b54`), merged `2baa3a4`; the drafts of these records (`2d82e53`, merged `13d45f1`); this record; the release (recorded after the tag) | `c7aa7aa` (the visual fixes) |

The lanes merged into `lane/p9-int`: A `aa2a388`, C `7afaed2`, D `4ea85fe`, F `5cd72ad`, B
`75cb866` and E `cbf08b1`; the fix wave's core area at `09c7ad1` and its UI area at `8a70fb2`.
P9-T01 is the umbrella: the spec, plan and tasks (`71f8e47`) and the design review rounds
(`b01774b`, `c8e5dc8`).

## Probe facts

P9-S1 ran before any lane, on macOS arm64, with the agent in temporary folders under a sandbox
profile that denied every outbound connection but the local fake model service, the libraries'
sources read as locked, and the bundler's own metadata function run into scratch
([spike S12](../spikes/s12-release-1-0-probe.md)). Its rulings, in short:

1. M1: the gate's own encoder measures the first chunk on `26bf67d` at 173,610 B (not the spec's
   173,447 B, from another encoder), so that is Plan 9's one cap. The window calls through
   `invoke` free 3,204 B and P9-T02's stubs and wires cost 477 B (170,883 B), which leaves
   2,727 B for the lanes' allowances; the Markdown syntax stays in the first chunk.
2. M2: every budget stands; the planned imports make no shared chunk, as `ContextMenu` joins the
   `openWith` chunk.
3. E1: the agent answers every request, its settings included, only when its start hooks end
   (6.1 s and 40.1 s for hooks of 6 s and 40 s), a silent tool server holds the first turn until
   30 s but not those answers, and no init frame comes before the first prompt. Mode, model and
   effort asked before the answer applied to the first turn in every order tried, but the library
   promises no order, so a message stays held behind pending options, sent in the order model,
   effort, mode.
4. E2: plugin commands and skills are named `<plugin>:<name>` (a skill also carries its bare name
   as an alias), built-ins bare, the same in the command list and the init frame; slash matching
   stays on names.
5. E3: subagent calls send `local_agent` task frames, backgrounded, with or without the background
   flag; a foreground shell sends none; a command monitor's frames say `local_bash`, told apart
   only by its `Monitor` tool call; a workflow sends `local_workflow` with `workflow_name`.
6. E4: with today's config the framework adds a nonce to `style-src`, which voids
   `'unsafe-inline'`; with `dangerousDisableAssetCspModification: ["style-src"]` it serves
   `style-src 'self' 'unsafe-inline'` and no nonce, and `script-src` keeps its hashes. Only a
   context built in production form (`custom-protocol`, the assets embedded) serves a policy at
   all, so the policy test runs in a gate run of its own.
7. E5: on macOS the notification library's delegate has no "present while frontmost" answer, and a
   send is handed to the system without a result, so the test's result line says "Handed to the
   system"; nothing else loses notifications while Peroun is behind.
8. E6: a second launch's arguments arrive as lossy strings with the program first; macOS's
   open-file event can come before `setup`, when only state managed on the builder exists; nothing
   handles a `-psn_` argument; the declared types' and installer hooks' exact lines.
9. E7: the capability file is unchanged; the app picker runs `pick_file` off the main thread, and
   an `.app` package is one pickable file with the filter `app` in `/Applications`.
10. E8: with the native file drop on, the page gets no `dragover` or `drop` on macOS and Windows,
    so the tree drag is pointer-driven and also ends on `pointercancel` and
    `lostpointercapture`.
11. E9: the rows that need a real desktop are P2-T16's "Release 1.0 (1.0.0)" list.

## The owner's bugs: causes and fixes

| Bug | Cause (the spec's Research) | Fix |
| --- | --- | --- |
| 1. No mode, model or effort before anything happened | The agent answers only once its start hooks end (R1); the model and effort pills rendered only with the model list in, the mode pill only with a mode known; the settings were asked with a 3 s limit and a later answer dropped; a mode change waited inside the agent library while the host gave up after 30 s, and a message sent meanwhile went straight into the agent's input | P9-T03: the sidecar keeps pending picks and answers at once, sends them when the agent answers and holds a message behind them; a failed mode returns the held messages and the pill shows the real mode; a late settings answer counts for 120 s; the pills show at once from the last known list, with "Starting the agent…" |
| 2. Slash suggestions stopped after one or two letters | The list kept names that start with what was typed, and plugin commands are `<plugin>:<command>`, so the command's own name matched nothing (R2) | P9-T04: `slashMatches` ranks a prefix of the name, then a prefix of a part split at `:`, `-`, `_` or `/`, then a contained match, at most 50 rows with "and N more" |
| 3. The message box changed height between panes | The toolbar was a wrapping row whose pills never shrank, so the send button wrapped to a second row (R3) | P9-T04: one non-wrapping row; pill values shrink with an ellipsis, menus open in full, and below 420 px the "effort" word and the settings note hide |
| 4. The Search panel's include field looked filled | `.search input { flex: 1 1 auto }` also grew the include field to the panel's height, and its placeholder read as a value (R4) | P9-T08: the grow rule for the search box only; a one-line field with "e.g. src/**/*.ts" |
| 5. Files looked empty | The framework's style nonce voided the page's `'unsafe-inline'`, so the editor's own style elements were refused and its gutter covered the text (R5); and a file in a repository nested in the folder was compared with the outer repository, which sees only an untracked folder | P9-T13: the page policy keeps its inline-style rule, pinned by the served-policy test; P9-T09: a file's own repository and "Not committed yet" for a new file; P9-T12: nested repositories marked from their own status |
| 6. Plain find and replace buttons | The same refused style elements left the editor library's find panel in the browser's look (R5) | P9-T13's policy, and P9-T07: a find and replace panel Peroun builds, in its tokens, both themes |
| 7. Buttons in the browser's own look | The transcript's two buttons had no class, and bare controls had no rule (R5, the screenshot) | P9-T08: `ui/controls.css` gives every bare control the app's border and shape at no specificity, with a disabled look for `aria-disabled`; the transcript's buttons take `toolbar-button` |

The asks had causes of their own too: tool details showed because a write's or edit's diff
rendered outside the row's open check (R7, P9-T05); a notification sent while Peroun was in front
was filed by macOS without a banner, and Peroun sent while focused whenever the session's tab was
hidden (R6, P9-T15); files from outside had no declared types, a dropped second-launch argument
list and no open-file handler (R8, P9-T13).

The verification round found one cause of its own: the Linux gate built its tests with full debug
information, which filled the container's disk (runs 1 to 3 of the gates below); its builds keep
line tables only now, as CI's do (R17, `a571d9c`).

## Gates

| Check | Commit | Result |
| --- | --- | --- |
| `cargo xtask check` (macOS) | `2baa3a4` | Pass in 635.5 s: nextest 2,108 passed, 53 skipped, then 166 passed, then the page policy run's 3; Vitest 584 files, 2,017 tests; sidecar 68 files (1 skipped), 477 passed, 6 skipped; bundle budget ok; coverage floors met (`app/src-tauri` 82.3 %, `peroun-tables` 89.6 %, `peroun-reader-protocol` 96.2 %, `app/ui` 95.1 % and `sidecar` 97.9 % of lines; `peroun-reader` has no coverage data and is not gated, `peroun-test-tools` and `xtask` are reported, not gated) |
| The gate's two test invocations | `2baa3a4` | Pass: `--workspace --exclude peroun-reader` runs its marker `parquet_off` (2 tests) among its 2,108; `-p peroun-reader -p peroun-tables` runs 166, with the Parquet tests (`parquet` 5, `parquet_bombs` 12, `parquet_group_bounds` 4, `parquet_handle` 1, `parquet_hostile` 6) and 30 of the reader's own; `gate_runs_parquet_off_and_parquet_tests` passed |
| The page policy run (`page_policy_keeps_inline_styles`, `script_policy_is_unchanged`) | `2baa3a4` | Pass: the gate's third run is 3 of 3 (those two and `page_policy_control_matches_the_config`), and the same three pass in the workspace run; `page_policy_run_is_in_the_gate` passed |
| `cargo xtask linux` | `2baa3a4`; runs 4 and 5 with `a571d9c` | Pass in run 5. The container's disk filled in runs 1 to 3 (R17). Run 1 (146 s) and run 2 (374 s) stopped while linking the test binaries ("No space left on device"), so no test ran; the gate's stale build units were pruned after run 1 and the cached Windows-target volume (29 GB, the Windows check having passed) removed after run 2. Run 3 (534 s) passed every step up to coverage: nextest 2,107 passed, 53 skipped, then 167, then the page policy run's 3; Vitest 584 files, 2,017 tests; sidecar 477 passed, 6 skipped; bundle budget, license lists and references ok. Its coverage step then stopped at the linker on a full disk (`cargo llvm-cov nextest` exit 101). Runs 4 and 5 add `a571d9c` (`lane/p9-linux-disk`: the gate's container builds keep line tables only, as CI's do) on a cleared volume. Run 4 (1,045 s, cold) passed every step but the UI coverage run, where the frozen blind test `snippets_select_the_first_placeholder` (`tests/editor-lsp/completion.test.tsx`) read `f` and a line break instead of `f(`: its fixed 150 ms pause raced the completion popup under coverage load in the VM. It passed in the same run's plain Vitest, in the macOS coverage run and in hosted CI, and it was not loosened. Run 5 (691.5 s, warm): pass, nextest 2,108 passed, 53 skipped, then 167, then 3; every coverage floor met (`app/src-tauri` 82.5 %, `peroun-tables` 89.6 %) |
| `cargo xtask windows-check` | `2baa3a4` | Pass, 42 s |
| Hosted Windows runner, Windows-only tests | `cbf08b1`, `8a70fb2`, `2baa3a4` | Pass: the hosted Windows job (`cargo xtask check` on `windows-latest`), whose test run holds these, passed on all three. `cbf08b1` held P4-T37's list and the first four outside-argument tests, `8a70fb2` added `a_relative_argument_counts_the_launch_folder` (the fix wave) and `2baa3a4` `windows_outside_args_end_to_end`, so the whole list passed on `2baa3a4`. The job logs need a sign-in, so the per-test lines were not read |
| Hosted CI, Linux, Windows and macOS | `cbf08b1`, `8a70fb2`, `2baa3a4` | Pass on all three, each job the full gate with its coverage floors: `cbf08b1` (Linux 29 min, macOS 39 min, Windows 48 min), `8a70fb2` (32, 37 and 46 min) and `2baa3a4` (34, 25 and 50 min). The run before them on `lane/p9-int` (`5cd72ad`, lanes A, C, D and F merged) failed two UI tests on all three, fixed before lanes B and E merged |
| Private-word `references` | `2baa3a4` | Pass, with a list of nine of the maintainer's private names (employer, account and internal tool names) written outside the repository for the run (`private words: 9`) and removed after it; no finding. In the full check above the list was not set ("private words: not set"), and addresses and home folders had no finding |
| Product-name sweep of every line added since 0.12.0 | `2baa3a4` | Pass: the four model and agent names, as P3-T18 searches them, over the 79,585 lines `git diff v0.12.0..2baa3a4` adds (the lock files and the notices left out, as the references step leaves them), hit 6 lines, all the sidecar's `createClaudeBackend` in three tests' imports and calls. A wider pass for agent, model and host names hits identifiers in code style only: the sidecar's `claude/` folder, the agent's own `.claude/settings.json` and program path in tests, its package name in the probe's record, a recorded task frame's model id in `fixtures/release-1-0/`, the demo tests' brand pattern, the repository's address in the README's 0.12.0 links and a test config, and the hosting service's name in the owner's steps and the task's release rows. None is app or demo text; nothing was changed |

## Bundle and binary

| Part | Budget | 0.12.0 | 1.0.0 |
| --- | --- | --- | --- |
| Initial JavaScript, gzip -9 | Plan 9's cap 173,610 B; lane allowances A 1,000, B 450, C 50, D 250, E 250, F 100 B | 173,198 B | 172,671 B (−527 B; 939 B under the cap) |
| Initial CSS, gzip -9 | none | 9,597 B | 10,371 B (+774 B) |
| `PaneDividers` / `treeDrag` / `NoticeSlot` / `openWith` / `outside` | 2 / 3 / 2 / 2 / 1 KiB (new) | — | 1,318 / 1,093 / 1,320 / 1,620 / 564 B; CSS of the second to fourth 287 / 486 / 851 B (`openWith`'s is the tree's stylesheet, which `ExplorerPanel` and `openWith` now share) |
| `webview` / `editorLibrary` / `notify` / `ExplorerPanel` / `SettingsView` | 4 / 119 / 2 / 7 / 5 KiB (from 2 / 118 / 1 / 6 / 4) | — (new in Plan 4b: 1,167 B) / 120,740 / 560 / 5,201 / 2,907 B; `ExplorerPanel` CSS 776 B | 3,588 / 120,754 / 790 / 6,230 / 3,596 B; `ExplorerPanel` has no CSS of its own now |
| `EditorView` / `TasksPanel` / `SearchPanel` / `TranscriptView` / `CodeView` | 16 / 6 / 5 / 2 / 18 KiB | 12,267 / 1,991 / 2,176 / 1,018 / 5,367 B; CSS of `EditorView`, `SearchPanel`, `CodeView` 1,245 / 777 / 1,433 B | 13,851 / 3,295 / 2,203 / 1,050 / 9,011 B; CSS 1,553 / 785 / 1,726 B |
| Lazy chunks without a budget | none | — | None: `bundle budget` passed, its two shared budgets (`agentsShared`, `configShared`) not built |
| `target/release/peroun` (macOS arm64), file size only, never run | none | 16,030,032 B, built from 0.12.0's release commit (`eb5e0c0`) | 17,798,128 B (+1,768,096 B, +11.0 %) on `2baa3a4`: Plan 4b's 17,715,456 B plus 82,672 B (+0.5 %) for Plan 9 |
| `peroun-reader`, per target | none | — | 2,785,536 B macOS arm64 on `2baa3a4` (the same as Plan 4b's); released: 2,787,472 B macOS arm64 (in the aarch64 `.dmg`), 2,954,328 B Linux x64 and 3,327,688 B Linux arm64 (in the `.deb` files), 3,250,176 B `peroun-reader.exe` in the portable Windows archive, all from the published v1.0.0 files |
| Installers, per target | none | The v0.12.0 release's files: `.dmg` 10,092,994 B (aarch64), 10,801,690 B (x64); `.deb` 12,608,928 B (arm64), 13,040,202 B (amd64); `.rpm` 12,616,739 B (aarch64), 13,044,127 B (x86_64); `.AppImage` 88,189,448 B (aarch64), 90,561,016 B (amd64); Windows `-setup.exe` 8,227,857 B, `.msi` 11,894,784 B, portable `.zip` 11,983,463 B | `.dmg` 12,852,267 B (aarch64), 13,766,171 B (x64); `.deb` 15,586,510 B (arm64), 16,090,520 B (amd64); `.rpm` 15,596,503 B (aarch64), 16,096,947 B (x86_64); `.AppImage` 90,937,864 B (aarch64), 93,415,928 B (amd64); Windows `-setup.exe` 10,606,210 B, `.msi` 14,835,712 B, portable `.zip` 14,982,062 B (the published v1.0.0 files) |
| `app_tree_has_no_parquet`, per target | — | — | Holds on `2baa3a4` for `aarch64-apple-darwin`, `x86_64-apple-darwin`, `aarch64-unknown-linux-gnu`, `x86_64-unknown-linux-gnu` and `x86_64-pc-windows-msvc` (`cargo tree -p peroun -e features --locked --target <triple>`: no `parquet`, no `peroun-reader` (only `peroun-reader-protocol`), no `peroun-tables` feature `parquet` or `reader`); the gate's `gate_4b::app_tree_has_no_parquet` passed; the release workflow runs no check of its own (`release.yml` has no tree step), so the gate's test is the check |

The bundle sizes are gzip -9 of the files the gate's `bundle budget` step wrote to
`target/ui-dist` on `2baa3a4`; the gate's own encoder prints the initial chunk as 168.8 KB. The
0.12.0 column is gzip -9 of `vite build app/ui` on an export of `e0c840e` (the same lock file),
which gives 0.12.0's recorded initial chunk, CSS, `CodeView` and `SettingsView` to the byte. The
binary is built with `cargo build --release -p peroun --features tauri/custom-protocol` after the
UI build (196 s, then 31 s for `cargo build --release -p peroun-reader`, with the Linux gate's
container building beside them), and only the file sizes are read.

## Browser checks

On the demo build served headlessly in the test browser driver with the framework's served page
policy as a response header (`target/served-policy.txt` from the page policy run, not the config's
`csp`): Plan 4b's eleven scenes, Plan 9's sixteen (`p9-new-session`, `p9-slash`, `p9-two-widths`,
`p9-context`, `p9-tools-folded`, `p9-tasks-bar`, `p9-find`, `p9-search`, `p9-transcript`,
`p9-new-file`, `p9-panes`, `p9-tree-drag`, `p9-nested`, `p9-link-menu`, `p9-notify`,
`p9-html-styles`), plus `chat`, `settings` and `editor`, in light and dark, at 1280×800, 900×700
and 1280×1200, with synthetic names served by the demo's mocked core.

- 180 of 180 loads pass after the fixes (172 of 180 before them); no page scroll, nothing past
  its box, no text cut, no console errors; in every scene no control in the browser's own look.
  The `chat-tasks` scene the README shots use (`chat` with one running and one finished task)
  passes its 12 loads too.
- In `p9-two-widths` both message boxes are 76 px tall with one toolbar row each, also at 320 and
  480 px pane widths, the open model menu wholly visible; in `p9-find` the editor's text right of
  the gutter and the panel's computed styles in the app's tokens; in `p9-html-styles` the inline
  styles applied, the outside stylesheet refused before any request and no script run.
- A fresh `chat` load without tasks fetches none of P4-T37's lazy chunks nor `treeDrag`,
  `NoticeSlot`, `openWith` or `TasksPanel`; it fetches `PaneDividers`, as the spec loads the
  dividers with two panes or more and `chat` has two (R16). The one-pane loads (`empty`,
  `first-prompt`) fetch no lazy chunk; `editor` fetches `openWith` for its tab's "Open with…"
  button (R16). Each part loads once its scene opens it.
- No request leaves the app's origin with each scene open, nor during P4-T37's interactions and
  Plan 9's (typing `/dra` in `p9-slash`, a mode pick in `p9-new-session`, a folded edit opened, a
  chip in `p9-tasks-bar`, next and previous in `p9-find`, a divider's keys, the link menu, the
  test countdown's Cancel): 0 over the loads and the 18 interactions. The 19 refusals logged are
  the preview frames' policy in `html-files` and `p9-html-styles`, so no request is made.
- Fixed in one wave and shot again (`c7aa7aa`, nine tests in
  `app/ui/tests/p9-visual/release-fixes.test.ts`, each failing on the unfixed sources): the
  placeholder stays on one line, so two message boxes side by side match (the six `p9-two-widths`
  failures); a squeezed mode pill clips its icons; the context line's warning icon is 1em square;
  a task chip keeps the space before its time; the tree drag's label takes the overlay's look; a
  nested repository's note gives way before the name; the transcript's two buttons sit in a row;
  a tab with an attention mark is wide enough for the mark and its close button (the two
  `p9-transcript` failures at 900×700); search matches colour the words inside them, the current
  match in the accent colours, at a contrast of 4.5 or more in both themes.

## Cross-lane tests

Plan 4b's `app/src-tauri/tests/follow_up_end_to_end.rs` runs as it is. New in
`app/src-tauri/tests/release_end_to_end.rs`, with temporary folders and a test repository made
with git. Results: the three that run off Windows pass in the gate on macOS (`2baa3a4`) and in
three runs of their own on the lane; `windows_outside_args_end_to_end` compiles and lints under
`cargo xtask windows-check` and runs on the hosted Windows runner (see the gates). The UI half of
the tree drop (`a_tree_drop_on_the_composer_attaches_the_file`,
`a_tree_drop_with_shift_inserts_the_mention_at_the_caret`) is among the 584 files the gate's
Vitest run passes.

- `outside_file_opens_end_to_end`: `paths_from_args` of a temporary file, `OutsideLog::record`,
  `take`, then `open_outside_with` and `viewer_text` on the answered id; a second open is refused.
- `nested_repository_diff_end_to_end`: an outer repository holding a nested one; the nested file's
  `file_facts` (lane C) and `files_list_with`'s `repo` flag (lane D) agree on the nested folder,
  and `git_file_diff_full` there counts the change.
- `tree_drop_attaches_end_to_end`: the real `attachment_add_tree_paths` path (`admit_tree_paths`,
  then the attachment store) attaches a file of a known folder to an open session and refuses one
  outside it; in `app/ui/tests/p9-release/`, lane D's drag over lane A's composer calls
  `attachmentAddTreePaths` with the path, and with Shift inserts the mention at the caret.
- `windows_outside_args_end_to_end` (`#[cfg(windows)]`, the hosted Windows runner): an argument
  list as the installer's "Open with" command line passes it opens the file through the log.

The release workflow's own tests in `xtask/tests/release_workflow.rs`:
`release_workflow_marks_off_main_tags_prerelease` and
`release_workflow_checks_the_windows_installer`, beside `release_workflow_shape`: all three pass
in the gate on `2baa3a4`; the two new ones failed on the workflow as it was. The installer check
itself runs on the hosted Windows runner in the dry run (see the release rows).

## Final review

Five reviewers (security, core, UI, spec, platform) on `cbf08b1`: all "Ready with fixes", with no
Critical, 4 Important and 22 Minor. The missing bring-forward on macOS's open event was named by
four of them (security, core, spec, platform). They were fixed in one wave in two areas, each
re-reviewed with no Critical or Important left: core (`2abc090`, `f52769a`, `df8852d`, `ed8f93b`,
`5f81235`, `522358e`, `3ab0155`, `7a3cdf4`, `f1719dc`, merged at `09c7ad1`; one new Minor) and UI
(`0932140`, `c231ab4`, merged at `8a70fb2`; three new Minors).

- Important, fixed: a pending mode that failed or timed out left the pill on the failed pick and
  the next message went out in the agent's own mode; now the sidecar sends the agent's real mode,
  or clears the pick, and the reducer restores the mode from before. A session whose held
  messages came back stayed "Running" with no turn to end; the host and the store now mark it
  ready. Panes were placed into the 4 px divider columns until the lazy dividers loaded; each pane
  now has its own column. The MSI's class command named the binary as `[#Path]` across features,
  which validation refuses; it is `[!Path]`, as the bundler's own rows write it, and the release
  dry run's MSI build is the proof.
- Minor, fixed: the macOS open event brings the window forward, through the helper the second
  launch uses; a path from outside is checked at 4,096 bytes as resolved against the launch
  folder; a first-launch name that is not UTF-8 opens, claimed by its lossy text; a later good
  mode clears an earlier failure; the first model list waits for a queued model or effort pick; a
  reload no longer puts returned texts back into the message box; the pills' tooltips carry the
  full value; the empty model menu line and the "and N more" row get their own look and role;
  a focused divider's line widens; one notice per batch of files from outside; tokens for the
  tasks bar's and tree drag's raw sizes; the page policy run builds only its test binary; the
  spec, plan and task files record the review (allowances, amendments, front matter with full
  SHAs, the installer check's wording, a test comment without a task id).
- Not taken, with the evidence: "R9's premise is false" (the bundler renders a WiX fragment only
  to find its extensions and compiles the file as written, so it cannot name the binary; the MSI
  keeps no `SupportedTypes` rows); "skip names that are not UTF-8" (the frozen blind test keeps
  them, so they are claimed by their lossy text instead).
- Left as Minor, from the re-reviews: a session whose held messages come back is marked ready even
  while an earlier turn, sent before the pick, still runs; the model tooltip with the last known
  list drops "your agent's default"; refusals of files from outside show once the whole batch has
  opened; a restored mode keeps the note from before the failed pick.

## Rulings

Made by the controller while the lanes ran and merged, under the owner's delegation; the binding
ones:

- The release workflow publishes a tag whose commit is not on `origin/main` as a pre-release and
  not the latest; the remote `main`, the tap, the bucket and the README's links stay on 0.12.0
  until the owner merges (R1).
- Tests from before Plan 9 that pin behaviour Plan 9 changes on purpose were updated by the lane
  that owns the new behaviour, each named in its report; a Plan 9 blind test was never weakened,
  and mechanics-only fixes were allowed where it contradicted the frozen interfaces (R2). Lane
  stub tests were retired by each lane's first implementer (R3).
- The page policy run starts only once `app/src-tauri/tests/page_policy.rs` exists (R4).
- Every "Open with…" caller passes a fresh viewer id for the pick, never a tab's, and `openWith`
  closes it after the pick (R5); `openWith` shows its own notice when the caller passes none (R12).
- Lane A's first-chunk allowance is 1,000 B and lane B's 450 B, out of the unallocated room; the
  cap stays 173,610 B (R6, R10).
- Lane B owns the permission card lines it changed to keep their diffs open (R7); P9-T02's feature
  commit is `b9e7e17` (R8).
- The MSI's WiX fragment writes no `SupportedTypes` rows, since a fragment is compiled as written
  and a fixed binary name is banned; the MSI keeps each type's `OpenWithProgids` and the class's
  open command, and the NSIS hook keeps `SupportedTypes` (R9). Its class command is `[!Path]`, so
  no row refers to a file across features (R15).
- Lane E's `AGENTS.md` change, naming `crates/peroun-winproc/src/open_with.rs` and the shell's
  "Open with" dialog in the existing `peroun-winproc` unsafe-code row, stands (R11).
- The fix wave edited the frozen `lib.rs` for the macOS open event (R13), and the failed pending
  mode's fix spanned the sidecar and the UI with one event shape (R14).
- A fresh load with two panes fetches `PaneDividers`, as the dividers load with two panes or
  more, and the editor tab's "Open with…" button fetches `openWith`; the fresh-load rule holds for
  one-pane loads, and the message box's pills at about 280 px wait for a later plan (R16).
- The Linux gate's container builds keep line tables only, as CI's do (R17); the cost is Linux
  gate backtraces without variable details.

## Manual checks added

One "Release 1.0 (1.0.0)" list in
[P2-T16](../tasks/P2-T16-manual-checks-on-a-real-desktop.md), in that file's form, for macOS,
Windows and Linux in a release build, from P9-S1 E9 and the lanes' reports, with Plan 4b's list as
its first part, retitled "Viewers follow-up (1.0.0)" with its carried rows, and "About Peroun shows
1.0.0" once at its end. Plan 9's rows: a new session in a folder whose start hooks take seconds
(pills at once, picks applied when the agent answers, a message sent right after a mode pick
running in that mode), and with a tool server that never answers; slash commands of the owner's
plugins; two panes of different widths with a pill's menu open; the editor's text and find bar in
the real app, in both themes; styles made at run time and the controls' look in the real app; the
tasks bar with a real subagent, a background shell command, a monitor and a workflow; files from
the system's file manager ("Open with" → Peroun), from `open -a Peroun <file>` with Peroun closed
and running, and a second launch, with the window brought forward; after installing, a `.json` and
a `.pdf` file's default app unchanged on Windows and Linux, and Peroun listed under "Open with";
"Open with…" from a link, the tree and the header (the macOS picker, the Windows dialog in front
and modal); the link menu from the keyboard; notifications with Peroun behind, in front with the
switch on and off, and the test with the countdown; dividers in a narrow window; tree drags;
nested repositories' marks.

## Known limits

- A pick before the agent answers applies a few seconds later, a message sent meanwhile waits for
  it, and a refused pick arrives as a notice.
- A message held behind a mode that fails or does not answer comes back unsent, without its
  images.
- The last known models can be a release old.
- Slash matching ignores descriptions.
- Tool rows start folded, with no setting.
- Ambient tasks show only in the panel.
- Nested repositories past 16 per tree show no marks.
- Files from outside are their own root, at most 20 at once, folders refused.
- On Linux Peroun is listed only under "Open with other application".
- "Open with…" is macOS and Windows only, the macOS picker lists applications as files, and
  programs and aliases are refused: on macOS and Linux by the executable bit, alias and bundle
  only, so a script without the executable bit opened with a terminal still runs, and on Windows
  by extension.
- On macOS no banner shows while Peroun is in front; the in-window notice does.
- The page allows inline styles, as its policy always said.
- A Markdown or HTML file opened from outside shows nothing beside it (its own root), as a dropped
  one; a file cut by the batch of 20 must be opened again.
- A second launch's file whose name is not UTF-8 is skipped, as the system hands its arguments
  over as text; a first launch's opens.
- On MSI installs, the "Open with" list names Peroun through each type's `OpenWithProgids` only.
- Foreground shell commands stay tool rows and never reach the bar; a monitor whose tool call the
  sidecar did not see, as in a resumed session, shows as a shell.
- While a model or effort pick is still being sent, the agent's model list can arrive up to 30 s
  after the agent answered; the pills keep the pending wording meanwhile.
- A session whose held messages come back is marked ready even while an earlier turn, sent before
  the pick, still runs; until that turn ends, Stop is hidden.
- In a narrow row the panes share the width equally at most; none can be narrowed below the row's
  width over the pane count.
- The tree drags one row at a time, and only inside Peroun.
- The tasks bar is per session; nothing counts tasks across sessions.
- On macOS "Handed to the system" is all Peroun can tell of a notification; whether its
  notifications are allowed cannot be read there.

## Release

| Step | Result |
| --- | --- |
| Dry run on `release-dry/1.0.0` | Pass on `2e95af7`: macOS, Linux x64, Linux arm64 and Windows built, the Windows installer check passed, publishing skipped; files `.dmg` 12,852,285 / 13,766,174 B, `.deb` 15,586,522 / 16,090,506 B, `.rpm` 15,596,496 / 16,096,944 B, `.AppImage` 90,937,864 / 93,415,928 B, `.msi` 14,831,616 B, `-setup.exe` 10,606,929 B, portable `.zip` 14,980,318 B. The full check on `2e95af7` then failed only `page_policy_control_matches_the_config` (the control config must equal `tauri.conf.json`, version included); `dd22055` bumps the fixture and the check passed (568.4 s). The dry run stands for `dd22055` (ruling R18: the change is a test fixture, in no bundle). Branch deleted |
| `release/1.0.0` pushed, `v1.0.0` tagged on it | `release/1.0.0` pushed at `dd22055`; annotated tag `v1.0.0` on it. The first three release runs got no hosted macOS runner ("not acquired by Runner of type hosted", a capacity shortage on macOS arm64); every other build passed, publishing was skipped and no release existed, so the tag was deleted and pushed again on the same commit, as [publishing.md](../publishing.md) says. The fourth run (52506692327) built every row |
| Release workflow publishes "Peroun 1.0.0", with `peroun-reader` in each installer, `peroun-reader.exe` in the portable Windows archive, the document types in the macOS bundle and the "Open with" hook in the Windows installers | Published 2026-12-29: "Peroun 1.0.0" with 11 files and `SHA256SUMS`. The checksums of the aarch64 `.dmg`, both `.deb` files and the portable `.zip` match. The aarch64 bundle reports 1.0.0, holds `peroun-reader` and declares 29 document types at rank `Alternate`; the `.deb` files hold `usr/bin/peroun-reader`; the portable archive holds `peroun-reader.exe`; the Windows installer check passed in the build job |
| The release is a pre-release and not the latest; `releases/latest` still answers v0.12.0 | `prerelease: true`, not a draft; `releases/latest` answers `v0.12.0` |
| Attestations | The API lists one build provenance attestation for the aarch64 `.dmg`'s digest |
| The remote `main`, the tap, the bucket and the README's download links | The owner tested 1.0.0 and asked for the merge on 2026-12-29: `main` fast-forwarded to `release/1.0.0` (`d6c4759`) and pushed; the tap (`Casks/peroun.rb`) and the bucket (`bucket/peroun.json`) at 1.0.0 from the release's `SHA256SUMS`, and `brew info` offers 0.12.0 → 1.0.0; the README's Linux lines at 1.0.0. Marking v1.0.0 as the latest, not a pre-release, is the owner's step on the release page (no GitHub CLI here); the apt repository and winget stay owner-run |

## The owner's steps after the merge

1. merge `release/1.0.0` into `main` and push it;
2. mark the GitHub release v1.0.0 as the latest and not a pre-release, from the release page's Edit
   (or `gh` on their own machine);
3. update the tap and the bucket as `docs/publishing.md` says;
4. update the README's download links and install commands to 1.0.0 in a `docs:` commit.

## Open: maintainer

- The P2-T16 "Release 1.0 (1.0.0)" rows on a real desktop, on each system, Plan 4b's among them
  (the real query tool's lockdown run and the early tab drag).
- The owner's steps above, after the manual test.
- After 1.0.0 ([P9-T17](../tasks/P9-T17-after-1-0.md)): Plans 5b and 6b first, as the owner
  decided; the spec's rows that wait for their conditions (a macOS banner in front, "Open with…"
  and declared types on Linux, folders from outside, a tasks count for all sessions); one action
  to unfold every tool detail of a turn, task chips that stop a task, several tree rows dragged at
  once and drags into the editor's text. Plan 4b's second follow-up (P4-T38) and Plan 8b's later
  list (P8-T27) keep their own placeholders.
