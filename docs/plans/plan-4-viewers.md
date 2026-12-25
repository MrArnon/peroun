# Viewers Implementation Plan (Plan 4)

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development to
> implement this plan task by task, with the blind-test protocol. Each task's status and its full
> detail live in `docs/tasks/<id>-<slug>.md`; this plan carries the rules shared by all of them.

**Goal:** a read-only viewer tab for code (with its git changes in place and as a diff, inline or
side by side), tables (CSV, TSV, spreadsheets, `.parquet`), images, PDF, Markdown, HTML,
notebooks, DOCX and PPTX; chat file links, the Changes view's "Open" and File → Open File… open
it; the macOS quick preview and the default app from its header. Release 0.7.0.

**Architecture:** the Rust core decides who may read a file (a chat link it resolved, a known
folder, its own dialog) and hands the webview an opaque id; it reads text, raw bytes, tables
(`peroun-tables`: `csv`, `calamine`, `parquet`), notebooks and slide outlines (`peroun-docs`),
and the whole-file diff (`peroun-git`). The UI adds one tab kind whose view, and every viewer
behind it, is a lazy chunk: a code view with a tokenizer worker (`prismjs`), a virtual grid, an
image view, a PDF view (`pdfjs-dist`), Markdown and HTML (sandboxed frame) views, a notebook view,
a DOCX view (`docx-preview` in a shadow root) and a slide outline.

**Tech stack:** as before, plus the dependencies the spec's Constraints name, all added in P4-T02.

**Spec:** `docs/specs/2026-12-26-viewers.md` (decided under the owner's delegation, with its
[Decisions](../specs/2026-12-26-viewers.md#decisions) and
[Measurements](../specs/2026-12-26-viewers.md#measurements)).

## Global Constraints

- In-app and public text names no brand or product. Tests use synthetic names (`alpha.csv`,
  `src/beta.ts`, `gamma.pdf`) and synthetic content made by the tests or committed under
  `fixtures/viewers/` by P4-S1.
- Initial JS ≤ 170 KiB gzip -9 and CSS ≤ 20 KiB (the bundle budget gate). P4-T02 moves the settings
  view into a lazy chunk first; the plan then adds at most 1.2 KiB of initial JS, split as each
  task file says. Every viewer, the tokenizer worker and each library is a lazy chunk with a file in
  `app/ui/lazy-chunks.d/`, added by the task that fills it (by P4-T02 for `ViewerView` and the
  nine views, whose placeholder chunks exist from P4-T02 on).
- No network calls or telemetry. No viewer fetches anything, and no document can make the webview
  fetch: HTML only in a `sandbox=""` frame with its own CSP; SVG only as an image; the PDF library
  gets bytes and no map or font URLs.
- The core reads only files the access rule allows (spec, Opening files → Security), by id after
  the first open; every read checks the id's path against its root again.
- Every program Peroun starts is an argument list. Git runs as for the Changes view
  (`GIT_OPTIONAL_LOCKS=0`, `GIT_TERMINAL_PROMPT=0`, `-c core.fsmonitor=false`, `--no-ext-diff`,
  `--no-textconv`, 10 s).
- Text from files renders as text nodes outside the sandboxed frame and the DOCX shadow root; code
  shows bidi and zero-width characters as visible marks.
- Light and dark from existing tokens plus the nine `--syntax-*` tokens per theme P4-T02 adds; AA
  contrast; colour never the only signal; WAI-ARIA patterns for toolbars, grids, tabs and dialogs;
  visible focus; animation only without `prefers-reduced-motion: reduce`.
- macOS, Windows and Linux; OS-specific code only in `#[cfg]` modules; paths through `Path`; CRLF
  tolerated.
- No lane edits a file the "Frozen after P4-T02" list below names.
- Each feature task adds one changelog fragment in `changelog.d/` with the name its task file gives.
- Commits: `test(<id>): …`, then `feat(<id>): …`; signed off (`-s`) with the `Co-Authored-By`
  trailer the orchestrator's instructions name; identity MrArnon
  `<max.polyakov.vrn@gmail.com>` only. Never `git stash`, never amend, never `--no-verify`, always
  explicit pathspecs. Full SHAs in task front matter.
- Comments say why, briefly; no task ids in code, comments or test names.

## Review Focus

1. `viewer_open` with a path outside every known folder that no chat link resolved and no dialog
   picked, with `../`, with a symlink out of a root, a FIFO, a device or an alternate stream →
   refused, nothing read (P4-T03, `paths_outside_every_root_are_refused`).
2. `viewer_open_relative` with `../../secret.txt`, an absolute path or a symlink out of the root →
   refused (P4-T03).
3. A PNG named `alpha.txt`, a text file named `beta.png`, an HTML file named `gamma.svg` → the kind
   comes from the bytes; an SVG never renders except as an `<img>` (P4-T03, P4-T15).
4. The hostile HTML fixture (script, inline handlers, `<meta http-equiv="refresh">`, a remote image,
   a CSS `url()`, a form, a link with `target=_top`) in the HTML view and as a notebook output →
   the frame has `sandbox=""`, the CSP meta comes first, and the probe's recording server sees no
   request (P4-S1, P4-T16, P4-T17, P4-T19).
5. The PDF view passes bytes and `PDF_OPTIONS` (`useWasm: false`, the app's decoder folder,
   `iccUrl: null`), and no `url`, `cMapUrl` or `standardFontDataUrl`; no annotation layer; the
   CSP allows neither `'unsafe-eval'` nor `'wasm-unsafe-eval'` (P4-T15,
   `pdf_library_gets_bytes_and_safe_options`; P4-T02, `csp_allows_blob_images_only`). The CSP
   does not reach the PDF worker, so the installed worker must hold no `eval` or `new Function`
   (P4-T15, `pdf_worker_never_evaluates`; P4-S1).
6. A repository whose config sets `core.fsmonitor`, `diff.external` and a textconv driver to a
   marker script → `git_file_diff_full` never runs it; an ignored file is refused (P4-T07).
7. Code with `<script>`, ANSI and U+202E → shown as text with a visible `<U+202E>` mark, in the
   file view and both diffs (P4-T12, P4-T13).
8. A DOCX whose styles target `body` and whose links point outside → the styles stay in the shadow
   root; a click on a link does nothing; a DOCX with an embedded HTML part (altChunk) creates no
   `iframe` at all, since `renderAltChunks` is off (P4-T18, `alt_chunks_never_render`).
9. A malformed spreadsheet, `.parquet` and notebook, a ZIP part that unpacks past its bound, an
   `.xlsx` with cells at `A1` and `XFD1048576`, an `.ods` repeat bomb and an XML part with a DTD →
   the fixed errors, refused before any large allocation. A failed allocation aborts the app,
   which `catch_unwind` cannot catch, so a bound checked after allocating is a crash, not a pass
   (P4-T05, P4-T06, P4-T08, P4-T09).
10. A 1,000,000-row CSV opens before it is counted; random pages are right while counting; sort
    holds one column's keys (P4-T05, P4-T06).
11. `qlmanage` is started as an argument list, only on macOS, one at a time (P4-T04).
12. The settings view and every viewer chunk are not loaded at start; initial JS grows by at most
    1.2 KiB after P4-T02's move (P4-T02, P4-T19).
13. A chat file link with the setting on opens one viewer tab per file at the line, keyed by the
    core's canonical path (one tab for a link and the Changes view to the same file); ⌘-click or
    Ctrl-click and kind `other` go to the default app (P4-T11).
14. A README with many relative images, reloaded often, never loses its tab's id: probes close
    their ids and ids leave least recently used first (P4-T03, P4-T16).

## Owner decisions

The owner set the scope (`docs/tasks/P4-T01-viewers.md`) and delegated every other call on
2026-12-25. The spec's [Decisions](../specs/2026-12-26-viewers.md#decisions) record each as
decision — why — cost if wrong. P4-S1's rulings amend the spec, this plan and the task files before
the lanes start.

## Lanes

The lanes run in parallel worktrees after P4-T02. No two lanes edit the same file; tasks within a
lane run in the order listed, and `depends_on` records that order.

| Lane | Tasks, in order | Files the lane owns |
| --- | --- | --- |
| 0 — probe and interfaces | P4-S1 → P4-T02 | `docs/spikes/s6-viewer-probe.md`, `fixtures/viewers/**`, `spike/p4/**` (ignored); then the files P4-T02 lists |
| A — file access | P4-T03 → P4-T04 | `app/src-tauri/src/viewer/{access,kind,read,quicklook}.rs`, `docs/adr/{0013-viewer-file-access,README}.md`; tests: new `app/src-tauri/tests/{viewer_access,viewer_kinds,viewer_read,quick_look}.rs` |
| B — tables | P4-T05 → P4-T06 | `crates/peroun-tables/src/**` (its `lib.rs` too), `crates/peroun-tables/tests/**`, `app/src-tauri/src/viewer/tables.rs`; tests: new `app/src-tauri/tests/viewer_tables.rs` |
| C — whole-file diff | P4-T07 | `crates/peroun-git/src/{changes,full}.rs`, `app/src-tauri/src/viewer/diff.rs`; tests: new `crates/peroun-git/tests/full_diff.rs`, `app/src-tauri/tests/git_full_diff.rs` |
| D — documents core | P4-T08 → P4-T09 | `crates/peroun-docs/src/**` (its `lib.rs` too), `crates/peroun-docs/tests/**`, `app/src-tauri/src/viewer/docs.rs`; tests: new `app/src-tauri/tests/viewer_docs.rs` |
| E — viewer shell | P4-T10 | `app/ui/src/viewer/{ViewerView.tsx,viewer.css,useStamp.ts}`, `app/ui/src/viewer/header/**`, `app/ui/lazy-chunks.d/ViewerView.json`; tests: new `app/ui/tests/viewer-shell/**` |
| F — routing | P4-T11 | `app/ui/src/workspace/{store,closedTabs}.ts`, `app/ui/src/workspace/{Workspace,SettingsView}.tsx`, `app/ui/src/keyboard.ts`, `app/ui/src/chat/FileLink.tsx`, `app/ui/src/changes/ChangesView.tsx`, `app/src-tauri/src/menu.rs`; tests: new `app/ui/tests/viewer-routing/**`, `app/src-tauri/tests/menu.rs` (extended) |
| G — code viewer | P4-T12 → P4-T13 | `app/ui/src/viewer/code/**`, `app/ui/src/viewer/tokens/**`, `app/ui/lazy-chunks.d/{CodeView,codeTokens}.json`; tests: new `app/ui/tests/code-viewer/**` |
| H — table grid | P4-T14 | `app/ui/src/viewer/table/**`, `app/ui/lazy-chunks.d/TableView.json`; tests: new `app/ui/tests/table-viewer/**` |
| I — images and PDF | P4-T15 | `app/ui/src/viewer/{image,pdf}/**`, `app/ui/lazy-chunks.d/{ImageView,PdfView,pdfLibrary,pdf.worker.min,jbig2_nowasm_fallback,openjpeg_nowasm_fallback}.json`; tests: new `app/ui/tests/media-viewer/**` |
| J — documents UI | P4-T16 → P4-T17 → P4-T18 | `app/ui/src/viewer/{markdown,html,frame,notebook,office}/**`, `app/ui/lazy-chunks.d/{MarkdownView,HtmlView,NotebookView,DocxView,PptxView,docxLibrary}.json`; tests: new `app/ui/tests/{markdown-html,notebook,office}-viewer/**`, `app/ui/tests/office-viewer-library/**` |
| — (after the lanes) | P4-T19 | `app/ui/src/demo/**`, `app/ui/tests/demo/**`, `docs/verification/plan-4.md`, `docs/tasks/P2-T16-manual-checks-on-a-real-desktop.md`, `CONTEXT.md`, `docs/architecture.md`, `README.md`, `CHANGELOG.md`, `changelog.d/**`, version files, `docs/tasks/**` front matter |

Each feature task also adds its own `changelog.d/<name>.<kind>.md`; the names differ.

Order: P4-S1 starts on `main` after 0.6.1 (P3-T40); P4-T02 after P4-S1. Then every lane starts at
once; no lane waits for another. Each lane merges after its own final `cargo xtask check` on a
rebase onto `main`. P4-T19 starts after all lanes have merged.

Frozen after P4-T02: `app/ui/src/api.ts`, `app/ui/src/viewer/{types,openFile,kinds,viewerApi}.ts`,
`app/ui/src/viewer/ViewerSlot.tsx`, `app/ui/src/changes/wordPairs.ts`, `app/ui/src/App.css`,
`app/ui/vite.config.ts`, `app/ui/tests/helpers/virtuoso.tsx`, `app/src-tauri/src/lib.rs`,
`app/src-tauri/src/links.rs`, `app/src-tauri/src/viewer/mod.rs`, `app/src-tauri/tauri.conf.json`,
`crates/peroun-git/src/lib.rs`, `xtask/src/{budget,check}.rs`, every `Cargo.toml`, `Cargo.lock`,
`app/ui/package.json`, `package-lock.json`, `deny.toml`, `typos.toml` and
`THIRD_PARTY_NOTICES.md`. A lane that needs a change there
reports it, and the orchestrator makes it on `main` and rebases the lanes.

Cross-lane facts that hold without shared files:

- Every new command exists from P4-T02, answering "Not available yet" until its lane replaces the
  stub; UI lanes test against mocks, so no UI task waits for the core.
- `viewer::access::granted(app, id)` exists from P4-T02 (a stub that refuses) and is filled by
  P4-T03. Lanes B, C and D call it only in their thin command wrappers; their tests target their
  `*_with` functions on paths, as Plan 3c's git readers do.
- `app/ui/src/viewer/kinds.ts` lazily imports one placeholder view per kind from P4-T02; each lane
  replaces only its own view's file. P4-T02 imports the slot, so every view's chunk exists from
  P4-T02 on, and adds the ten view budgets (`ViewerView` and the nine views) with the spec's sizes;
  a lane whose task file lists one of them as created finds it present and keeps it, and adds the
  budgets of the other chunks it makes (workers, libraries, decoders).
- The tokenizer interface (`viewer/tokens/{tokenize,languages}.ts`, `viewer/tokens/CodeBlock.tsx`)
  exists from P4-T02 with plain-text placeholders; lane G fills it in P4-T12; lane E shows
  `languageName` in the header, lane J uses `CodeBlock` for fenced code and notebook cells.
- `changes/wordPairs.ts` (the Changes view's word pairing, moved out of `HunkView.tsx` by P4-T02)
  is read by lane G; `HunkView` keeps its behaviour.
- `ViewerTabProps.epoch` grows when a session in the tab's folder ends a turn (lane F, P4-T11);
  the shell reloads its view when it changes (lane E, P4-T10).
- `markdown/MarkdownBody.tsx` and `frame/SandboxFrame.tsx` are made by P4-T16 and used by P4-T17,
  in the same lane.
- The probe's fixtures (`fixtures/viewers/**`) and recording server are read-only for every lane.
- Lazy views import their wrappers from `viewer/viewerApi.ts`, never new ones from `api.ts`, so
  the first chunk does not grow with the lanes; only lane F's routing adds initial code.
- UI tests drive the virtual list through `app/ui/tests/helpers/virtuoso.tsx` (P4-T02); each view
  passes only the props its task names.
- `ResolvedPaths::check_with_root` (P4-T02) gives lane A a link's root without touching
  `links.rs`.
- From P4-T02 on the bundle gate fails on any lazy chunk without a budget; a lane whose chunk the
  bundler names differently from its budget file reports it, and the orchestrator adjusts the
  chunk-naming function in `vite.config.ts` (P4-S1: no chunk groups, which pull the first chunk's
  modules into shared chunks).

---

### P4-S1: Viewer webview probe (lane 0, first)

In the app on macOS and in the test browser driver's two engines (standing in for the Windows and
Linux webviews): the sandboxed `srcdoc` frame against a hostile HTML fixture with a local recording
server; the PDF library and its worker under the app's CSP; raw IPC bytes and `blob:` images; image
types per engine; `prismjs` in a module worker; `docx-preview` in a shadow root; `qlmanage -p` from
the app; the app's binary growth with the new crates; the chunk names the build gives the libraries,
and every chunk the planned import graph emits; the Windows and Linux rows of the webview checks go
to the P2-T16 list for the real app. Done: `docs/spikes/s6-viewer-probe.md`, `fixtures/viewers/**`
with `README.md`, the recording server, and the rulings applied to the spec, this plan and the
tasks.

### P4-T02: Interfaces, room and slots (lane 0, after P4-S1 and 0.6.1)

The settings view moves to a lazy chunk; every dependency, type, stub, command registration, slot
and placeholder view lands; the CSP gains `blob:` for images; nine syntax tokens per theme; the word
pairing moves to its own module; four wrappers in `api.ts`, seventeen in `viewerApi.ts`;
`check_with_root`; the virtual-list test helper; a stricter lazy gate (`.mjs`, no unbudgeted lazy
chunk) with a chunk-naming function, exact-name matching, a copy step for the two PDF image
decoders that the dev server serves too, and budgets for today's chunks; the workspace imports the
slot so every viewer chunk is built; `calamine` 0.41 with `zip` 9.1 (no default features) and
`quick-xml` 0.42. **Tests:**
`viewer_wrappers_invoke_their_commands`, `initial_api_holds_four_viewer_wrappers`,
`virtuoso_helper_renders_the_chosen_range`, `check_with_root_answers_the_root`,
`mjs_chunks_are_measured`, `unbudgeted_lazy_chunks_fail`, `exact_names_match_their_budget`,
`repository_lazy_chunks_all_have_budgets`, `unbuilt_budgets_pass`, `settings_view_is_a_lazy_chunk`,
`viewer_slot_is_lazy`,
`open_links_setting_defaults_on`, `open_links_setting_survives_storage_failure`,
`word_pairs_match_the_changes_view`, `syntax_tokens_exist_in_both_themes`,
`syntax_tokens_meet_contrast`, `viewer_types_serialise_in_camel_case`, `view_kind_names`,
`csp_allows_blob_images_only`.

### P4-T03: File access, kinds and reads (lane A)

The access rule and opaque ids; kinds from bytes and names; text decoding; raw bytes; stamps;
default app and folder through the link rule; the Open File dialog; ADR 0013. **Tests:**
`link_paths_are_admitted`, `known_folder_files_are_admitted`, `picked_files_are_admitted`,
`paths_outside_every_root_are_refused`, `dot_dot_and_symlinks_cannot_leave_a_root`,
`special_files_are_refused`, `relative_resources_stay_in_the_root`,
`relative_opens_are_granted_by_path`, `ids_are_opaque_and_closed`, `reads_check_the_root_again`,
`atomic_saves_keep_the_id`, `grants_are_bounded`, `paths_have_no_verbatim_prefix`,
`relative_is_from_the_root`, `repo_needs_a_known_root`, `kinds_come_from_bytes`,
`misleading_names`, `svg_needs_an_svg_root`, `zip_kinds_by_part`, `text_versus_binary`,
`notebooks_by_name_and_brace`, `language_hints`,
`limits_per_kind`, `utf8_and_bom`, `utf16_with_bom`, `other_bytes_are_lossy`,
`crlf_is_normalised_and_reported`, `text_over_the_limit_is_too_large`, `bytes_are_raw`,
`stamps_change_with_the_file`, `gone_file_has_no_stamp`, `default_app_rule_is_the_link_rule`.

### P4-T04: Quick preview on macOS (lane A)

`qlmanage -p` as an argument list for an admitted file, one at a time; absent on other systems.
**Tests:** `command_is_an_argument_list`, `other_systems_have_none`,
`a_second_preview_replaces_the_first`, `paths_stay_one_argument`, `unavailable_elsewhere_says_so`.

### P4-T05: Tables: CSV and spreadsheets (lane B)

`peroun-tables`: the table model; CSV and TSV with delimiter, encoding and header sniffing, a
background row index and pages; spreadsheets by sheet with dates, errors and cached formula values;
memory bounds checked before any allocation (ZIP directory limits, counted part sizes, declared
dimensions, an ODS pre-scan of the non-empty box); legacy `.xls` left to the default app and a
compact cell store for `.xlsx` and `.xlsb`. **Tests:** `sniffs_comma_tab_semicolon_and_pipe`,
`extension_breaks_ties`, `quoted_fields_hold_delimiters_and_breaks`, `encodings`,
`ragged_rows_are_padded`, `header_guess`, `header_switch`, `pages_while_counting`,
`random_pages_after_counting`, `crlf_rows`, `empty_file`, `xlsx_sheets_and_values`,
`dates_errors_and_formulas`, `ods_sheet`, `sheet_cell_bound`, `ods_repeat_bomb_is_refused`,
`ods_trailing_empty_repeats_open`, `zip_bombs_are_refused`, `lying_zip_headers_are_caught`,
`repetitive_small_parts_pass_the_ratio`, `sheet_without_dimension_is_counted`, `xls_is_unsupported`,
`malformed_files_fail_cleanly`.

### P4-T06: Tables: Parquet, sort, find and commands (lane B)

`.parquet` by row group with its schema; sorting one column; find; the table commands with at most
16 open tables, each read on a guarded worker thread. **Tests:** `parquet_schema_and_rows`,
`parquet_codecs`, `brotli_is_refused`, `nested_values_as_json`, `parquet_pages_across_row_groups`,
`sort_numbers_dates_and_text`, `empty_cells_sort_last`, `sort_is_bounded`,
`sort_back_to_file_order`, `find_forwards_and_backwards`, `find_does_not_wrap`,
`state_keeps_sixteen_tables`, `a_panicking_reader_answers_the_fixed_error`, `page_limit_is_clamped`,
`table_dto_shapes`.

### P4-T07: Whole-file diff (lane C)

`peroun-git::file_diff_full` and `git_file_diff_full`: the Changes view's diff with the whole file
as context, same base, rules and limits. **Tests:** `whole_file_is_one_hunk`,
`unchanged_file_has_no_hunks`, `empty_tree_base`, `untracked_is_all_added`,
`renames_keep_the_old_side`, `limits_are_the_changes_limits`, `whole_file_in_a_subfolder`,
`repository_programs_never_run`,
`ignored_files_are_refused`, `crlf_lines`, `full_diff_needs_a_known_folder`,
`paths_must_stay_inside`, `dto_matches_git_file_diff`.

### P4-T08: Notebooks in the core (lane D)

`peroun-docs::notebook`: nbformat 4 into the bounded model; output choice by type; ANSI removed;
attachments; fixed errors. **Tests:** `cells_in_order`, `source_as_string_or_list`,
`language_from_metadata`, `output_preference`, `stream_and_error_outputs`, `ansi_is_removed`,
`attachments_in_markdown_cells`, `svg_outputs_are_images`, `bounds_cut_and_say_so`,
`old_or_broken_notebooks_fail_cleanly`, `notebook_dto_shapes`.

### P4-T09: Slide outlines in the core (lane D)

`peroun-docs::slides`: slides in deck order with titles, text and levels, tables, pictures, notes,
hidden marks and the thumbnail, through bounded ZIP and XML reading. **Tests:**
`slides_in_deck_order`, `titles_text_and_levels`, `tables_and_pictures`,
`notes_and_hidden_slides`, `thumbnail_when_present`, `zip_bomb_parts_are_refused`,
`doctype_is_refused`, `missing_parts_fail_cleanly`, `control_characters_are_removed`,
`slides_dto_shapes`.

### P4-T10: Viewer shell (lane E)

The lazy `ViewerView`: open by path, header toolbar, the kind's lazy view, fixed errors, the
stamp poll and reload, quick preview, default app and folder, close on unmount. **Tests:**
`opens_the_file_and_shows_its_header`, `location_is_relative_inside_the_folder`, `kind_labels`,
`kind_view_is_lazy`, `other_and_too_large_offer_the_default_app`, `errors_are_fixed_lines`,
`header_buttons_call_the_core`, `quick_preview_only_when_offered`, `stamp_change_reloads`,
`epoch_change_reloads`, `gone_file_says_so`, `polling_stops_when_hidden`,
`closes_the_id_on_unmount`, `names_are_inert`.

### P4-T11: Opening files from links, Changes and the menu (lane F)

The viewer tab kind, one per file, beside its source tab; chat links by the setting and the
modifier; Changes "Open" in diff mode; File → Open File… and ⌘O or Ctrl+O; the reopen stack; the
turn epoch; the setting in Settings. **Tests:** `link_opens_a_viewer_tab_at_the_line`,
`modifier_click_uses_the_default_app`, `setting_off_uses_the_default_app`,
`other_kind_goes_to_the_default_app`, `refused_link_falls_back_to_the_default_app`,
`one_tab_per_file`, `reopening_moves_to_the_new_line`, `opens_beside_the_source_tab`,
`changes_open_shows_the_diff`, `open_file_uses_the_core_dialog`, `cancelled_dialog_opens_nothing`,
`viewer_tabs_are_not_saved`, `closed_viewer_tab_reopens`, `turn_end_bumps_the_epoch`,
`settings_switch_round_trips`, Rust `menu_has_action_items_with_accelerators` (extended).

### P4-T12: Code viewer (lane G)

The tokenizer worker with 28 grammars and its client; languages from names, extensions and `#!`
lines; the virtual line view with numbers, syntax colours and visible marks; wrap, go to line,
find; a link's line centred and marked; `CodeBlock`. **Tests:** `lines_and_numbers`,
`tokens_render_as_spans_with_classes`, `plain_until_tokens_arrive`, `large_files_stay_plain`,
`long_lines_stay_plain`, `language_from_name_extension_and_shebang`, `worker_message_shape`,
`prism_tokens_flatten`, `worker_never_listens_by_itself`, `bidi_marks_are_visible`,
`markup_is_text`, `go_to_line`, `link_line_is_centred_and_marked`, `find_counts_and_moves`,
`match_case`, `wrap_toggle_is_kept`, `crlf_and_lossy_notes`, `code_block_highlights`,
`code_view_is_lazy`.

### P4-T13: Changes in the code viewer (lane G)

The in-place overlay from the whole-file diff: tints, removed rows, word marks, gutter shapes, the
summary line; Diff mode inline and side by side, three lines or the whole file; next and previous
change. **Tests:** `lines_are_classified_from_the_full_diff`,
`removed_rows_sit_above_the_next_line`, `changed_lines_get_word_marks`, `gutter_shapes_per_kind`,
`hide_removed_lines`, `summary_line_counts`, `inline_diff_uses_three_lines_of_context`,
`whole_file_widens_the_context`, `side_by_side_pairs_runs_with_fillers`,
`next_and_previous_change`, `not_shown_reasons`, `outside_a_repository_asks_nothing`,
`refresh_on_reload`, `hidden_text_names_each_kind`, `diff_text_is_inert`.

### P4-T14: Table grid (lane H)

The lazy `TableView`: paged virtual grid, sticky header with sort, row numbers, typed alignment,
sheet tabs, header switch, keys, copy, cell bar, find, status line. **Tests:**
`opens_and_shows_the_first_page`, `pages_load_on_scroll`, `counting_status_updates`,
`sheets_switch`, `header_toggle`, `sort_cycles_and_sets_aria_sort`, `numbers_align_right`,
`widths_from_the_first_rows`, `keys_move_the_selection`, `copy_cell_and_row`,
`cell_bar_shows_the_full_value`, `find_selects_the_cell`, `no_more_matches`, `status_line`,
`closes_on_unmount`, `reload_keeps_the_selection_and_first_row`, `cell_text_is_inert`,
`table_view_is_lazy`.

### P4-T15: Images and PDF (lane I)

The lazy `ImageView` (blob URL, fit, 100%, zoom, pan) and `PdfView` (the library behind a small
interface, lazy pages watched by an observer, text layer, page jump, zoom, find, password message,
the two JavaScript image decoders as app files; both keep their place on reload). **Tests:**
`image_shows_through_a_blob_url`, `fit_and_actual_size`, `zoom_keys_and_wheel`,
`dimensions_in_the_toolbar`, `undecodable_image_says_so`, `svg_only_as_an_image`,
`blob_urls_are_revoked`, `pdf_library_gets_bytes_and_safe_options`, `pdf_worker_never_evaluates`,
`pages_render_when_visible`,
`page_jump_and_count`, `pdf_zoom`, `pdf_find_moves_to_the_page`, `password_pdf_says_so`,
`pdf_reload_keeps_the_page`, `image_reload_keeps_zoom_and_scroll`, `pdf_is_destroyed_on_unmount`,
`pdf_library_is_lazy`, `image_and_pdf_views_are_lazy`.

### P4-T16: Markdown and HTML (lane J)

`MarkdownBody` and the lazy `MarkdownView` (relative links and images through the core, inert
remote ones, highlighted fences, front matter, Source); `SandboxFrame` and the lazy `HtmlView`.
**Tests:** `markdown_renders_with_tables_and_tasks`, `relative_links_open_in_a_viewer`,
`anchor_links_scroll`, `other_links_are_inert`, `relative_images_load_through_the_core`,
`remote_images_are_not_loaded`, `fenced_code_is_highlighted`, `front_matter_is_a_code_block`,
`source_toggle_shows_the_code_view`, `percent_escapes_are_decoded`,
`attachments_resolve_to_data_urls`, `reload_keeps_the_scroll_offset`, `html_frame_is_sandboxed`,
`csp_meta_comes_first`,
`csp_meta_with_and_without_a_head`, `html_source_toggle`, `views_are_lazy`.

### P4-T17: Notebooks (lane J)

The lazy `NotebookView`: cells with labels, Markdown with attachments, highlighted code in the
notebook's language, every output kind, Collapse outputs, the cut note. **Tests:**
`cells_in_order_with_labels`, `markdown_cells_with_attachments`,
`code_is_highlighted_in_the_notebook_language`, `text_and_stream_outputs`, `image_outputs`,
`html_outputs_are_sandboxed`, `error_outputs`, `omitted_outputs_say_their_type`,
`collapse_outputs`, `truncated_notebook_says_so`, `output_text_is_inert`,
`reload_keeps_the_first_cell`, `notebook_view_is_lazy`.

### P4-T18: DOCX and PPTX (lane J)

The lazy `DocxView` (the library into a shadow root, fonts ignored, inert links, zoom) and
`PptxView` (slide cards with notes, hidden marks, tables, pictures and the thumbnail); embedded
HTML parts, tracked changes and comments off, images as `data:` URLs. **Tests:**
`docx_renders_into_a_shadow_root`, `docx_options_are_safe`, `alt_chunks_never_render`,
`document_styles_stay_in_the_shadow_root`, `links_are_inert_with_their_address`, `docx_zoom`,
`docx_failure_says_so`, `docx_library_is_lazy`, `slides_show_in_order_with_numbers`,
`levels_and_bullets`, `tables_and_pictures`, `notes_fold`, `hidden_slides_are_marked`,
`thumbnail_above_the_first_slide`, `slide_text_is_inert`, `reload_keeps_the_scroll_offset`,
`office_views_are_lazy`.

### P4-T19: Verification and 0.7.0 (after the lanes)

- [ ] Gates on merged `main`; bundle table against 0.6.1; binary size against 0.6.1.
- [ ] Demo scenes for every viewer; checks with the test browser driver at three sizes in both
  themes; no viewer chunk at start; no request outside the app while each viewer is open;
  findings fixed in one wave.
- [ ] `docs/verification/plan-4.md`; P2-T16 manual checks; `CONTEXT.md`, architecture, README.
- [ ] Changelog; version 0.7.0; push, tag `v0.7.0`, release workflow, tap, bucket, README links.

## Deferred

Plan 4b (`P4-T20`, planned): comments on diff lines sent to the agent and per-hunk accept or
reject; filters and SQL over tables; HTML with its relative files; slide rendering; notebook
widgets and coloured tracebacks; PDF outlines and character maps; a preview pane on Windows and
Linux; dropping a file on a pane to view it. Plan 5 (the editor) reuses the code viewer's change
overlay and opens chat links at the line.
