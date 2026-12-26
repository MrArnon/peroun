# Editor Implementation Plan (Plan 5)

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development to
> implement this plan task by task, with the blind-test protocol. Each task's status and its full
> detail live in `docs/tasks/<id>-<slug>.md`; this plan carries the rules shared by all of them.

**Goal:** a viewer tab for a text file switches to editing in place, with the viewer's colours,
its change overlay, find and replace and safe atomic saves that never overwrite changes made on
disk; a file tree, quick open and search in files; the Changes view's staged and not staged
lists; diagnostics, hover, go to definition and completion from installed language servers for
Python; HTML, CSS, JavaScript, TypeScript and JSON; C#; Rust; and C and C++, each while it stays
cheap. Release 0.8.0.

**Architecture:** the Rust core decides who may write a file (the viewer's access rule, a known
folder or the dialog, never `.git`, never a server-named file) and writes it atomically after a
hash check (`peroun-edit`); it lists folders and searches with `git grep` and reads the index
(`peroun-git`); it runs language servers the owner installed, after per-folder consent, through a
bounded client (`peroun-lsp`) and hands the webview small capped answers. The UI adds the edit
mode to the viewer tab; the editor (`EditorView`, with the modular editor library as its own lazy
chunk), the file tree, quick open, search and the language settings are lazy chunks; the first
chunk gains only the routing, the keys and the unsaved-editor guards, after three chat parts move
out to make room.

**Tech stack:** as before, plus the dependencies the spec's Constraints name, all added in P5-T02.

**Spec:** `docs/specs/2026-12-27-editor.md` (decided under the owner's delegation, with its
[Decisions](../specs/2026-12-27-editor.md#decisions) and
[Measurements](../specs/2026-12-27-editor.md#measurements)).

## Global Constraints

- In-app and public text names no brand or product; a program the language table runs appears
  only as its command, in code style. Tests use synthetic names (`alpha/`, `src/beta.ts`,
  `fake-sample`) and synthetic content made by the tests or committed under `fixtures/editor/` by
  P5-S1 and the language tasks' test authors.
- Initial JS ≤ 170 KiB gzip -9 and CSS ≤ 20 KiB (the bundle budget gate). P5-T02 moves three chat
  parts into lazy chunks first; the plan then adds at most 1.5 KiB of initial JS, 0.6 KiB in
  P5-T02 and 0.9 KiB in P5-T10 (P5-S1's M1). As Plan 4 ruled, those shares are guidance; the gate
  and the plan cap, P5-T02's measured result of the moves plus 1,536 B (172,748 B in P5-S1's
  build), are binding. Every new view and library is a lazy chunk with a file in
  `app/ui/lazy-chunks.d/`, all added by P5-T02.
- No network calls or telemetry by the app. Language servers are the owner's programs, started
  only after consent; the JSON server gets no schema associations. Tooling (`cargo xtask lsp`,
  the CI `lsp` job) may download pinned servers.
- The core writes only what the write rule allows (spec, section 2), after a hash check, through
  a temporary file and a rename (a file with several hard links is refused on Unix), in the file's
  own encoding
  and line ends.
- Every program Peroun starts is an argument list. Git runs as for the Changes view
  (`GIT_OPTIONAL_LOCKS=0`, `GIT_TERMINAL_PROMPT=0`, `-c core.fsmonitor=false`, `--no-ext-diff`,
  `--no-textconv`, 10 s). A language server's arguments are its table row's only.
- Input Peroun does not control (a server's output, `git` output, file names, file text) is read by
  bounded code Peroun owns, with exact byte and count limits checked before allocating.
- Text from files and servers renders as text nodes (hover Markdown through the chat's renderer);
  the editor shows bidi and zero-width characters as visible marks.
- Light and dark from existing tokens plus the `--editor-*` and `--diag-*` tokens P5-T02 adds; AA
  contrast; colour never the only signal; WAI-ARIA patterns for trees, comboboxes, listboxes and
  dialogs; visible focus; animation only without `prefers-reduced-motion: reduce`.
- macOS, Windows and Linux; OS-specific code only in `#[cfg]` modules; paths through `Path`; CRLF
  tolerated and kept.
- The owner's window rule holds for every check: no app window, no visible browser, no `open -a`;
  the browser checks run headless, and anything needing a real window is a P2-T16 row.
- No lane edits a file the "Frozen after P5-T02" list below names.
- Each feature task adds the changelog fragment its task file names.
- Commits: `test(<id>): …`, then `feat(<id>): …`; signed off (`-s`) with the `Co-Authored-By`
  trailer the orchestrator's instructions name; identity MrArnon
  `<max.polyakov.vrn@gmail.com>` only. Never `git stash`, never amend, never `--no-verify`, always
  explicit pathspecs. Full SHAs in task front matter.
- Comments say why, briefly; no task ids in code, comments or test names.

## Review Focus

1. `editor_save` on a file outside every known folder that was not picked, on a server-named
   grant, under `.git` (`.git/hooks/pre-commit`), on a lossy or non-text file, and after the
   folder stopped being known → refused, nothing written (P5-T03,
   `git_folders_are_never_written`, `save_checks_the_rule_again`).
2. A file changed on disk since it was loaded, or gone → `conflict`, nothing written; "Keep mine"
   saves only with the disk's hash (P5-T03, P5-T08).
3. A save that fails part-way (a read-only folder, a full disk in P5-S1's container check) leaves
   the old bytes and no temporary file; permissions and symbolic links survive, and a file with a
   second hard link is refused (Unix); UTF-8
   with a BOM, UTF-16 and CRLF round-trip byte for byte (P5-T03).
4. `editor_compare` and every git command on the hostile repository (`core.fsmonitor`,
   `diff.external`, a textconv driver, `core.pager`, a clean filter) never run its marker
   (P5-T03, P5-T04, P5-T05).
5. `files_list` with `..`, an absolute path, a NUL, or through a link that leads out → refused;
   `.git` never listed (P5-T04).
6. `files_search` with a query starting with `-`, an include of `/etc`, `../x` or `:(top)x` → the
   query is text, the include refused; ignored and binary files are never searched; 2,000 matches,
   500 files and 10 s bound it (P5-T04).
7. `git status` never writes the index (`GIT_OPTIONAL_LOCKS=0`; P5-T05,
   `status_does_not_write_the_index`).
8. No language server starts in a folder before "Turn on" (P5-T07,
   `no_server_starts_without_consent`); a program comes only from the table on the `PATH` or the
   core's dialog; the webview never names one.
9. A server message with an oversized, missing, repeated or malformed `Content-Length`, or 8,193 B
   of headers → refused before its body is read, and the server stopped; answers are decoded into
   capped types, never into a whole-message value (P5-T06).
10. `workspace/applyEdit` → `applied: false`; unknown server requests → "method not found"; a
    definition naming a file outside every known folder is granted read-only, a non-text file or a
    non-`file:` URI dropped (P5-T06, P5-T07).
11. Hover and completion documentation, diagnostics' messages, file names and search lines with
    `<script>`, `<img>`, ANSI and U+202E → text with visible marks, never markup (P5-T08, P5-T09,
    P5-T11, P5-T12).
12. Closing a dirty tab, a pane, the window or quitting never drops unsaved text without the
    dialog; a failed save cancels the close (P5-T10).
13. The app's keys win inside the editor; ⌘S saves once (P5-T08, P5-T10).
14. None of the new chunks loads at start; initial JS ends within 1.5 KiB over P5-T02's moves
    (P5-T02, P5-T10, P5-T19).
15. A dirty editor survives a remount (a tab moved to another pane, a gone file, a reopen): its
    text, undo and mark stay, and the guards still ask (P5-T02, P5-T08, P5-T10).
16. The editor's own save and a turn end never reload it or raise a conflict: stamp first, then
    hash (P5-T08, `own_save_does_not_reload`).
17. A 16 MiB server message of minimal items decodes under a 64 MiB peak of resident memory on
    Unix (P5-T06, `bulk_completion_decodes_within_a_bounded_peak`).
18. A server that stops reading never blocks a caller, the hub or the quit; eight stuck servers
    stop within 3 s (P5-T06, P5-T07).
19. Each language's integration test runs the real server under `cargo xtask lsp` and fails, never
    skips, when the server is missing (P5-T14 to P5-T18).

## Owner decisions

The owner set the scope (`docs/tasks/P5-T01-editor.md` and the original design) and delegated every
other call on 2026-12-26. The spec's [Decisions](../specs/2026-12-27-editor.md#decisions) record
each as decision — why — cost if wrong. P5-S1's rulings amend the spec, this plan and the task
files before the lanes start.

## Lanes

The lanes run in parallel worktrees after P5-T02, except lane L, which starts when lane D has
merged (its integration tests drive the real client). No two lanes edit the same file; tasks
within a lane run in the order listed, and `depends_on` records that order.

| Lane | Tasks, in order | Files the lane owns |
| --- | --- | --- |
| 0 — probe and interfaces | P5-S1 → P5-T02 | `docs/spikes/s7-editor-probe.md`, `fixtures/editor/**` but `lsp/`, `spike/p5/**` (ignored); then the files P5-T02 lists |
| A — saving | P5-T03 | `crates/peroun-edit/src/**` (its `lib.rs` too), `crates/peroun-edit/tests/**`, `app/src-tauri/src/editor/save.rs`, `docs/adr/0014-editor-writes.md`; tests: new `app/src-tauri/tests/editor_save.rs` |
| B — folders and search | P5-T04 | `crates/peroun-git/src/grep.rs`, `app/src-tauri/src/editor/{tree,search}.rs`; tests: new `crates/peroun-git/tests/grep.rs`, `app/src-tauri/tests/{editor_tree,editor_search}.rs` |
| C — git index | P5-T05 | `crates/peroun-git/src/status.rs`, `app/src-tauri/src/editor/git.rs`; tests: new `crates/peroun-git/tests/status.rs`, `app/src-tauri/tests/editor_git.rs` |
| D — language client | P5-T06 → P5-T07 | `crates/peroun-lsp/src/{documents,framing,sample,server,table,types}.rs` (keeping `Row`), `app/src-tauri/src/editor/lsp.rs`, `docs/adr/0015-language-servers.md`; tests: new `crates/peroun-lsp/tests/{framing,documents,types,server,table}.rs`, `app/src-tauri/tests/editor_lsp.rs` |
| E — editor | P5-T08 → P5-T09 | `app/ui/src/editor/**` but `editorApi.ts`, `dirty.ts`, `types.ts` and `lsp/LanguageSettingsSlot.tsx`; `app/ui/src/viewer/code/CodeView.tsx` (the diff note); tests: new `app/ui/tests/{editor,editor-lsp}/**` |
| F — routing and guards | P5-T10 | `app/ui/src/workspace/{store,closedTabs}.ts`, `app/ui/src/workspace/{Workspace,UnsavedDialog}.tsx`, `app/ui/src/keyboard.ts`, `app/ui/src/viewer/header/Header.tsx`, `app/src-tauri/src/menu.rs`, `app/src-tauri/src/editor/guard.rs`; tests: new `app/ui/tests/edit-routing/**`, `app/src-tauri/tests/editor_guard.rs`, `app/src-tauri/tests/menu.rs` (extended) |
| G — tree, quick open, search | P5-T11 → P5-T12 | `app/ui/src/{explorer,quickopen,search}/**` but the three slots; tests: new `app/ui/tests/{explorer,quick-open,search}/**` |
| H — staged view | P5-T13 | `app/ui/src/changes/{ChangesView,FileRows,SideSwitch}.tsx`, `app/ui/src/changes/{sides.ts,changes.css}`; tests: new `app/ui/tests/changes-staged/**` |
| L — languages (after lane D) | P5-T14 → P5-T15 → P5-T16 → P5-T17 → P5-T18 | `crates/peroun-lsp/src/languages/**`, `crates/peroun-lsp/tests/lang_*.rs`, `fixtures/editor/lsp/**`, `xtask/src/lsp.rs`, `.github/workflows/ci.yml` (the `lsp` job); tests: new `xtask/tests/lsp_installs.rs` |
| — (after the lanes) | P5-T19 | `app/ui/src/demo/**`, `app/ui/tests/demo/**`, `docs/verification/plan-5.md`, `docs/tasks/P2-T16-manual-checks-on-a-real-desktop.md`, `CONTEXT.md`, `docs/architecture.md`, `README.md`, `CHANGELOG.md`, `changelog.d/**`, version files, `docs/tasks/**` front matter |

Each feature task also adds its own `changelog.d/<name>.<kind>.md`; the names differ.

Order: P5-S1 starts on `main` after 0.7.0 (P4-T19); P5-T02 after P5-S1. Then lanes A to H start at
once; no one of them waits for another. Lane L starts when lane D has merged into the integration
branch. Each lane merges after its own final `cargo xtask check` on a rebase onto `main`. P5-T19
starts after all lanes have merged.

Frozen after P5-T02: `app/ui/src/api.ts`, `app/ui/src/editor/{editorApi,dirty,types}.ts`,
`app/ui/src/editor/lsp/LanguageSettingsSlot.tsx`,
`app/ui/src/{explorer/ExplorerSlot,search/SearchSlot,quickopen/QuickOpenSlot}.tsx`,
`app/ui/src/viewer/{types,openFile,kinds}.ts`, `app/ui/src/viewer/{ViewerView,ViewerSlot}.tsx`,
`app/ui/src/workspace/{ActivityBar,Shell,SettingsView}.tsx`,
`app/ui/src/chat/{ChatView,MessageList,ToolCard}.tsx`, `app/ui/src/App.css`,
`app/ui/vite.config.ts`, `app/ui/src/ui/icons.tsx`, `app/ui/tests/helpers/**`,
`app/src-tauri/src/lib.rs`,
`app/src-tauri/src/editor/{mod,lsp_types}.rs`, `app/src-tauri/src/viewer/access.rs`,
`app/src-tauri/tauri.conf.json`, `crates/peroun-git/src/{lib,changes}.rs`,
`crates/peroun-lsp/src/lib.rs`,
the `Row` type in `crates/peroun-lsp/src/table.rs`, `xtask/src/{main,budget,check}.rs`, every
`Cargo.toml`, `Cargo.lock`, `app/ui/package.json`, `package-lock.json`, `deny.toml`,
`typos.toml`, `THIRD_PARTY_NOTICES.md`, `docs/adr/README.md` and every lazy-chunk budget file. A
lane that needs a change there reports it, and the orchestrator makes it on `main` and rebases
the lanes.

Cross-lane facts that hold without shared files:

- Every new command exists from P5-T02, answering "Not available yet" until its lane replaces the
  stub; UI lanes test against mocks of `editor/editorApi.ts` and `api.ts`, so no UI task waits for
  the core.
- `ViewerState::origin` and `grant_read` exist from P5-T02 with their behaviour; lane A reads
  origins for the write rule, lane D grants server-named files with `grant_read`.
- `editor/dirty.ts` is complete from P5-T02: lane E registers editors, marks them and parks a
  dirty editor's state across a remount, lane F's guards and Save All read it (and drop parked
  state when a tab closes), lanes G and H follow it for "not saved" marks and refreshes. Its keys
  are the core's canonical plain paths; the tree builds the same form from `FolderList.root`.
- `ViewerView` (frozen) passes `gone` to the editor, keeps the kind view's first shown line
  (`onTopLine`, which lane E's `CodeView` reports) and gives the header `onEdit`, which lane F's
  Edit button calls; `ShellHandle.showView` and `Shell`'s `onView` exist from P5-T02 for lane F.
- `peroun-git`'s `changes.rs` helpers (`filters_off`, `inside`, `ignored_flags`, `batches`, the
  untracked-file diff) are `pub(crate)` from P5-T02 for lanes B and C, and `diff_no_index` is real
  for lane A; `peroun_edit::text::hash_hex` and `peroun_lsp::table::row_for` are real and tested
  from P5-T02, so every lane's coverage step has data for both new crates.
- The editor reuses Plan 4's modules as they are: `viewer/tokens/{tokenize,languages}.ts` and
  `tokens.css`, `viewer/code/changes/model.ts`, `viewer/code/lines.tsx`,
  `viewer/markdown/MarkdownBody.tsx`, `viewer/tokens/CodeBlock.tsx`, `changes/HunkView.tsx` and
  `changes/visible.tsx`; no lane edits them.
- Lane E owns the one-line diff note in `viewer/code/CodeView.tsx`; lane F owns the Edit button in
  `viewer/header/Header.tsx`; no other lane touches `viewer/**`.
- Lazy views import their wrappers from `editor/editorApi.ts` (or Plan 4's `viewer/viewerApi.ts`),
  never new ones from `api.ts`, so the first chunk does not grow with the lanes; only lane F's
  routing and guards add initial code.
- UI tests drive the editor library in the test DOM only along the paths P5-S1's E1 found to work,
  through `app/ui/tests/helpers/editor.ts` (added by P5-T02): no pointer, coordinates or scrolling;
  hover and go to definition through the functions behind them.
- The fake language server `fixtures/editor/fake-lsp.mjs` and the probe's fixtures are read-only
  for every lane; `fixtures/editor/lsp/<group>/` belongs to lane L's test authors.
- The language table is lane L's (`languages/`); lane D's tests build their own rows, so lane D
  never waits for a language.
- From P5-T02 on the bundle gate fails on any lazy chunk without a budget; a lane whose chunk the
  bundler names differently from its budget file reports it, and the orchestrator adjusts the
  chunk-naming function in `vite.config.ts`.
- A language task that the cheap rule stops ends lane L there: it and the later language tasks
  move to `plan-5b-editor-follow-up` as `planned` (P5-T14 says how), and P5-T19 waits only for
  what landed.

---

### P5-S1: Editor probe (lane 0, first)

Measurements first: the real build's chunks for the planned import graph and the room the three
chat moves make (M1), the library versions to pin (M2), the binary growth of the two crates (M3).
Then, headless and in the containers: the editor library in the test DOM (E1) and in both engines
under the CSP (E2), tokens as decorations on a 1 MB file (E3), the key collisions (E4), an atomic
replace on three systems (E5), language servers' child processes (E6) and their install and start
(E7), `git grep` (E8) and `git status` (E9) shapes on a 100,000-file repository, the quit and
close hooks (E10); the real-app rows go to P2-T16 (E11). Done: `docs/spikes/s7-editor-probe.md`,
`fixtures/editor/**` with `README.md` and the fake language server `fake-lsp.mjs`, and the rulings
applied to the spec, this plan and the tasks.

### P5-T02: Interfaces, room and slots (lane 0, after P5-S1)

The three chat parts move to lazy chunks; every dependency, type, stub, command registration,
slot and placeholder view lands; edit mode routes text kinds to the lazy editor; two activity
views; the unsaved-editor registry, complete; grant origins and read-only grants; editor tokens;
chunk names and budgets; the two crate skeletons, the `peroun-git` and `peroun-lsp` exports and the
`Row` type; ADR placeholders; `cargo xtask lsp` routed. **Tests:**
`editor_wrappers_invoke_their_commands`, `initial_api_holds_two_editor_wrappers`,
`chat_parts_load_lazily`, `new_slots_are_lazy`, `activity_bar_has_files_and_search`,
`edit_mode_routes_text_kinds_to_the_editor`, `gone_keeps_the_editor_in_edit_mode`,
`edit_starts_at_the_first_shown_line`, `shell_shows_a_view_on_request`, `dirty_registry`,
`parked_editors_stay_dirty_and_savable`,
`editor_tokens_exist_in_both_themes`, `editor_tokens_meet_contrast`,
`editor_types_serialise_in_camel_case`, `enum_names`, `grant_origins_are_recorded`,
`server_grants_are_read_only_reads`, `lsp_is_a_subcommand`, `hash_hex_is_sha256`,
`row_for_finds_by_extension`, `empty_rows`, `diff_no_index_compares_two_files`,
`failed_open_with_parked_text_mounts_the_editor_gone`.

### P5-T03: Saving files (lane A)

`peroun-edit`: loading with the hash and line ends (UTF-16 damage lossy), encoding back, the
hash-checked atomic save (refusing files with several hard links on Unix), compare through git
outside any repository; the write rule and the
three commands; ADR 0014. **Tests:** `decodes_as_the_viewer_does`, `line_ends_are_found`,
`encode_round_trips_byte_for_byte`, `hash_is_sha256_hex`, `too_large_and_special_files`,
`saves_replace_the_file_atomically`, `a_changed_file_is_a_conflict`,
`a_gone_file_is_a_conflict_without_a_base`, `keep_mine_saves_with_the_disk_hash`,
`permissions_are_kept`, `symlinks_keep_pointing_at_the_file`, `hard_linked_files_are_refused`,
`long_names_save`, `a_file_grown_past_the_limit_is_a_conflict`, `utf16_damage_is_lossy`,
`picked_files_under_git_are_refused`,
`a_failed_write_leaves_the_old_file`, `read_only_files_are_refused`, `too_large_bytes_are_refused`,
`compare_shows_disk_against_the_text`, `compare_runs_no_repository_configuration`,
`known_folder_files_are_writable`, `picked_files_are_writable`,
`link_files_outside_known_folders_are_read_only`, `server_grants_are_read_only`,
`git_folders_are_never_written`, `lossy_and_non_text_files_are_read_only`,
`save_checks_the_rule_again`, `kind_change_is_refused`, `line_ends_and_encoding_round_trip`,
`compare_answers_a_file_diff`, `save_outcome_shapes`.

### P5-T04: Folder listing and search in the core (lane B)

One folder level of a known folder, sorted and bounded, `.git` hidden, links marked and not
followed; `git grep` with the Changes view's safety, marks per occurrence, UTF-16 columns, caps and
the time limit. **Tests:** `fixed_strings_are_marked_on_every_occurrence`, `case_and_whole_word`,
`regular_expressions`, `a_query_starting_with_a_dash_is_text`, `include_glob`,
`ignored_and_binary_files_are_not_searched`, `outside_a_work_tree`, `unicode_columns_are_utf16`,
`long_lines_are_cut_around_the_match`, `caps_stop_the_search`, `odd_file_names_are_literal`,
`regex_hits_never_split_a_character`, `crlf_lines_lose_their_cr`, `stop_ends_a_run`,
`invalid_patterns_say_so`,
`repository_programs_never_run`, `lists_one_level_sorted`, `git_folder_is_hidden`,
`rel_must_stay_inside`, `links_are_marked_not_followed`, `folders_are_bounded`,
`odd_names_are_counted`, `files_list_needs_a_known_folder`, `search_needs_a_known_folder`,
`a_newer_search_stops_the_older`,
`results_have_relative_paths`, `search_dto_shapes`.

### P5-T05: Staged and unstaged changes in the core (lane C)

`git status` with both marks per path, untracked, ignored, renames, conflicts and the branch,
without writing the index; the staged and the unstaged diff of one file. **Tests:**
`staged_and_unstaged_marks`, `both_sides_of_one_file`, `untracked_and_ignored`,
`renames_have_the_old_path`, `conflicts_are_marked`, `branch_or_detached`, `not_a_repository`,
`status_does_not_write_the_index`, `status_is_bounded`, `paths_are_relative_to_the_folder`,
`staged_diff_is_index_against_head`, `staged_diff_before_the_first_commit`,
`untracked_unstaged_diff_is_all_added`, `side_diffs_keep_the_limits`, `ignored_files_are_refused`,
`repository_programs_never_run`, `status_needs_a_known_folder`, `paths_must_stay_inside`,
`status_dto_shapes`.

### P5-T06: Language server client (lane D)

`peroun-lsp`: the capped framing reader, capped answer types, documents with UTF-16 changes, the
server process with fixed answers to its requests, time-outs, cancellation and an ordered stop, the
table's lookups, the sample driver for the language tests. **Tests:** `reads_one_message`,
`reads_split_and_joined_messages`, `oversized_lengths_are_refused_before_reading`,
`missing_or_repeated_lengths_are_malformed`, `non_digit_lengths_are_malformed`,
`headers_over_the_limit_are_refused`, `non_ascii_headers_are_malformed`, `end_of_input`,
`writes_content_length_frames`, `utf16_positions_map_to_bytes`, `changes_apply_in_order`,
`bad_changes_ask_for_resync_and_change_nothing`, `completion_is_capped`,
`completion_bytes_are_budgeted`, `completion_edits_stay_on_one_line`,
`hover_markup_becomes_one_string`, `diagnostics_are_capped`, `locations_from_each_shape`,
`unknown_fields_are_ignored`, `undecodable_input_answers_nothing`,
`bulk_completion_decodes_within_a_bounded_peak`, `bulk_hover_list`, `bulk_diagnostics`,
`initialize_declares_only_the_used_capabilities`, `documents_reach_the_server`,
`full_sync_servers_get_whole_text`, `server_requests_get_fixed_answers`, `events_arrive`,
`answers_are_decoded`, `requests_time_out`, `a_newer_request_cancels_the_older`,
`oversized_or_malformed_messages_stop_the_server`, `shutdown_then_exit_then_kill`,
`exit_by_itself_is_reported`, `a_server_that_stops_reading_is_stopped_not_waited_on`,
`start_answers_starting_before_initialize`, `configuration_sections_are_dotted`,
`resolve_works_per_document`, `sample_check_drives_the_fake_server`, `stderr_is_kept_to_the_ring`,
`children_follow_the_ruling`, `rows_find_their_files`, `programs_are_found_on_the_path_in_order`,
`root_is_the_nearest_marker_inside_the_folder`.

### P5-T07: Language features in the core (lane D)

The hub: consent per folder in `editor.json`, one server per group and root, at most 8, idle stops
and bounded restarts, opaque document ids, edits with resync, capped answers, read-only grants for
named files, diagnostics and status events, programs only from the table or the dialog; ADR 0015.
**Tests:** `no_server_starts_without_consent`, `consent_is_kept_per_folder`,
`only_known_folder_files_start_servers`, `missing_programs_say_not_found`,
`one_server_per_group_and_root`, `servers_are_capped_at_eight`, `idle_servers_stop`,
`restarts_are_limited`, `doc_ids_are_opaque_and_closed`, `changes_reach_the_server_and_resync`,
`diagnostics_events_name_the_doc`, `definition_targets_are_checked_and_granted`,
`completion_items_are_numbered_and_resolved`, `status_events_follow_the_server`,
`turning_a_folder_off_stops_its_servers`, `chosen_programs_replace_the_table`, `lsp_dto_shapes`,
`nested_known_folders_use_the_innermost`, `diagnostics_are_coalesced`,
`completion_lists_carry_no_documentation`,
`shutdown_all_takes_at_most_3_s_with_eight_stuck_servers`,
`an_unanswering_server_does_not_freeze_the_hub`.

### P5-T08: Editor view (lane E)

The lazy `EditorView` on the editor library: the viewer's tokens as decorations, visible marks,
the change overlay with "not saved" marks, saves with line ends, conflicts with compare, reloads,
read-only states, the status strip, key precedence, comments, indentation, the diff note.
**Tests:** `opens_the_text_with_its_base`, `edits_mark_the_file_unsaved`,
`save_sends_text_base_and_line_ends`, `saved_answer_updates_the_base`, `conflict_shows_the_bar`,
`keep_mine_saves_with_the_disk_hash`, `reload_drops_changes_after_asking`,
`show_changes_opens_the_compare_dialog`, `clean_editor_reloads_and_keeps_the_cursor`,
`own_save_does_not_reload`, `turn_end_without_a_change_keeps_undo`,
`dirty_editor_shows_the_bar_only_for_another_hash`, `dirty_editor_survives_a_remount`,
`gone_keeps_the_text`, `hidden_mixed_file_does_not_ask`, `very_long_lines_are_not_edited`,
`mod_click_does_not_add_a_cursor`, `altgr_text_is_typed_not_bound`,
`tokens_build_only_for_the_viewport`, `gone_file_offers_copy_and_close`, `mixed_line_ends_ask_once`,
`line_end_switch`, `read_only_states_say_why`, `tokens_become_decorations`,
`tokens_map_through_edits_until_the_answer`, `large_files_stay_plain`, `bidi_marks_are_visible`,
`markup_is_text`, `overlay_marks_lines_from_the_full_diff`, `edited_lines_get_the_not_saved_mark`,
`hide_removed_lines_folds_the_widgets`, `app_keys_win`, `go_to_line_with_ctrl_g`,
`find_and_replace_panel`, `comment_toggle_uses_the_language_marks`, `indentation_is_guessed`,
`link_line_and_column`, `agent_busy_line`, `done_returns_to_the_viewer`,
`diff_note_for_unsaved_files`, `editor_is_lazy`.

### P5-T09: Language features in the editor (lane E)

The consent bar, UTF-16 change sync, diagnostics with gutter shapes and F8, hover through the
chat's Markdown renderer, go to definition, completion with resolve and snippets, the server item,
and Settings → Language servers. **Tests:** `opens_a_document_once`,
`consent_bar_turns_the_folder_on`, `not_now_lasts_the_window`, `changes_are_sent_as_utf16_ranges`,
`multi_cursor_changes_apply_in_sequence`, `no_server_loads_no_glue`,
`resync_sends_the_whole_text`, `diagnostics_show_marks_and_messages_as_text`,
`stale_diagnostics_are_dropped`, `problems_step_with_f8`, `hover_renders_markdown_as_text`,
`definition_moves_in_the_file`, `definition_opens_other_files_at_the_line`,
`several_targets_show_a_list`, `no_definition_says_so`, `completion_lists_and_accepts`,
`documentation_is_resolved_and_shown_as_text`, `snippets_select_the_first_placeholder`,
`older_completion_answers_are_dropped`, `server_item_follows_status`,
`closing_the_editor_closes_the_document`, `language_settings_list_programs_and_folders`,
`language_settings_is_lazy`.

### P5-T10: Edit mode, saving keys and close guards (lane F)

The tab's edit mode and column, opening for editing from the navigation tools, the Edit button
and key, Save, Save All, Quick Open, Files and Search in the keys and the menu, `agentBusy`, the
views' folder, the tab, pane, window and quit guards with the core holding the quit. **Tests:**
`edit_button_switches_the_tab_to_edit_mode`, `edit_key_in_a_viewer_tab`,
`tree_quick_open_and_search_open_for_editing`, `side_opens_in_the_next_pane`,
`chat_links_still_open_the_viewer`, `one_tab_per_file_keeps_edit_mode`,
`save_from_key_and_menu_saves_once`, `altgr_text_is_typed_not_saved`,
`moving_a_dirty_tab_to_another_pane_keeps_it`, `quit_with_nothing_dirty_exits_at_once`,
`count_is_reported_at_mount`, `blocked_files_are_named`,
`save_key_and_menu_save_the_focused_editor`, `save_all_saves_every_dirty_editor`,
`closing_a_dirty_tab_asks`, `closing_a_pane_asks_once`, `dirty_count_reaches_the_core`,
`quit_request_asks_and_answers_the_core`, `quick_open_key_opens_the_dialog`,
`files_and_search_keys_open_their_views`, `focused_folder_feeds_the_views`,
`agent_busy_follows_live_turns`, `edit_tabs_are_not_saved_across_restart`,
`closed_edit_tab_reopens_in_edit_mode`, Rust `holds_only_with_unsaved_editors`,
`a_page_load_resets_the_count`,
`a_new_count_after_confirming_still_lets_go`, `menu_has_action_items_with_accelerators`
(extended).

### P5-T11: File tree (lane G)

The lazy `ExplorerPanel`: a tree loaded one level at a time, git marks, dimmed ignored entries,
"not saved" marks, a folder menu, a context menu, the refresh rules, the tree keys. **Tests:**
`shows_the_folder_root`, `folder_menu_switches`, `folders_load_when_opened`,
`errors_show_with_retry`, `git_marks_and_ignored_dim`, `changed_folders_get_a_dot`,
`deleted_files_still_show`, `not_saved_marks`, `links_outside_do_not_open`,
`enter_opens_for_editing`, `context_menu_actions`, `refresh_keeps_open_folders`,
`refreshes_on_epoch_visibility_and_saves`, `bounds_notes`, `tree_keys_follow_the_aria_pattern`,
`type_ahead`, `names_are_inert`, `explorer_is_lazy`.

### P5-T12: Quick open and search in files (lane G)

The lazy `QuickOpen` dialog over `workspace_files` with `name:line`, and the lazy `SearchPanel`
with its toggles, include glob and grouped results. **Tests:**
`asks_workspace_files_after_a_pause`, `late_answers_are_dropped`,
`keys_move_and_open_for_editing`, `mod_enter_opens_to_the_side`, `name_colon_line`,
`empty_field_shows_recent`, `notes`, `escape_returns_focus`, `combobox_roles`,
`quick_open_is_lazy`, `searches_after_a_pause`, `toggles_and_include_reach_the_query`,
`results_group_by_file`, `marks_sit_on_the_match`, `opens_at_line_and_column`,
`caps_and_time_notes`, `invalid_pattern_says_so`, `collapse_all`, `result_text_is_inert`,
`search_panel_is_lazy`.

### P5-T13: Staged and unstaged in the Changes view (lane H)

The switch between all, staged and not staged changes with counts, each row's side diff, conflicts
and refresh after a save. **Tests:** `switch_shows_all_staged_and_not_staged`,
`counts_beside_each_choice`, `rows_fetch_their_side`, `file_in_both_lists`,
`renames_show_the_old_path`, `conflicts_say_so`, `ignored_entries_never_show`,
`choice_is_kept_per_window`, `refresh_after_a_save`, `not_a_repository_hides_the_switch`,
`all_keeps_the_old_view`.

### P5-T14 to P5-T18: Languages (lane L, after lane D)

One task per step of the owner's priority list: Python (P5-T14, which also adds `cargo xtask lsp`
and the CI `lsp` job); HTML, CSS, JavaScript, TypeScript and JSON (P5-T15); C# (P5-T16); Rust
(P5-T17); C and C++ (P5-T18). Each adds its table rows and pinned installs, a synthetic sample
project and an integration test that `cargo xtask check` lists as ignored and `cargo xtask lsp`
runs with the real server, and records the cheap rule's check; a language that fails it stops the
lane, and it and the rest of the list move to Plan 5b. **Tests:** `python_row`, `python_sample`,
`lsp_installs_are_pinned`, `unknown_groups_are_refused`; `typescript_row`, `html_row`, `css_row`,
`json_row` and their `_sample`s; `csharp_row`, `csharp_sample`; `rust_row`, `rust_sample`;
`cpp_row`, `cpp_sample`.

### P5-T19: Verification and 0.8.0 (after the lanes)

- [ ] Gates on merged `main`, `cargo xtask lsp all` among them; bundle, binary and languages
  tables against 0.7.0.
- [ ] Demo scenes for the editor, conflicts, language features, the tree, quick open, search, the
  staged view and the language settings; headless checks at three sizes in both themes; no new
  chunk at start; no request outside the app while editing; findings fixed in one wave.
- [ ] `docs/verification/plan-5.md`; P2-T16 manual checks; `CONTEXT.md`, architecture, README.
- [ ] Changelog; version 0.8.0; push, tag `v0.8.0`, release workflow, tap, bucket, README links.

## Deferred

Plan 5b (`P5-T20`, planned): creating, renaming, moving and deleting files, Save As and writing a
deleted file back; staging and discarding; references, rename symbol, formatting, code actions,
signature help, outline and workspace symbols; a problems list; search and replace across files;
`.editorconfig` and encoding changes; backups of unsaved text; language features while reading;
Java, Kotlin and Scala, and any language the cheap rule stopped. Plan 8 (agent configuration)
builds on the editor's saves.
