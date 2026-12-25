# Composer and sessions Implementation Plan (Plan 3c)

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development to
> implement this plan task by task, with the blind-test protocol. Each task's status and its full
> detail live in `docs/tasks/<id>-<slug>.md`; this plan carries the rules shared by all of them.

**Goal:** images, files and @-mentions in the message box; a queue while the agent works; rewind
and fork from any of your messages; a Changes view per session; session names, pins, archive,
unread and a status filter; a tasks panel; new keys; a shell terminal tab. Release 0.6.0.

**Architecture:** the sidecar sends image blocks and message ids, turns on file checkpoints, and
adds rewind, fork, stop-task and background-task calls and a `task` event; the Rust core keeps
attachments per session (drop log, its own dialog, image checks), asks before a rewind, starts
forks, lists a folder's files and diffs through `peroun-git`, and opens a shell through the PTY
hub; the UI adds chips, a mention picker, a queue, message actions, a tasks strip, a Changes tab,
session marks and keys. Four lazy chunks keep the first paint as it is.

**Tech stack:** as before. No new runtime dependency in the UI or the crates.

**Spec:** `docs/specs/2026-12-25-composer-and-sessions.md` (decided under the owner's delegation,
with its [Decisions](../specs/2026-12-25-composer-and-sessions.md#decisions)).

## Global Constraints

- In-app and public text names no brand or product: "the agent". Tests use synthetic names
  (`alpha.png`, `src/beta.ts`, `fake-token-1234`).
- Initial JS ≤ 170 KiB gzip -9 and CSS ≤ 20 KiB (bundle budget gate); Plan 3c adds at most 4.2 KiB
  initial JS, split as each task file says. Lazy chunks with budgets: `ChangesView` 16 KiB,
  `TasksPanel` 6 KiB, `ImagePreview` 3 KiB, `SessionMenu` 4 KiB, each declared by a file in
  `app/ui/lazy-chunks.d/` from P3-T19 on.
- No network calls or telemetry from Peroun. The core reads only files the user picked (its dialog
  or a native drop it saw), never a file git ignores for the Changes view, and never file contents
  for the mention list.
- Every program Peroun starts is an argument list. Git runs with `GIT_OPTIONAL_LOCKS=0`,
  `GIT_TERMINAL_PROMPT=0`, `-c core.fsmonitor=false`, `--no-ext-diff` and `--no-textconv` where they
  apply, and a 10 s limit.
- Rewinding files passes a native confirmation in the core that lists the core's own dry run; no
  webview window can grant it. Forks never widen the permission mode; bypass is never sent.
- Text from files, diffs, tasks and the agent renders as React text: no Markdown, links or HTML.
  Names and paths with control or bidi characters are refused where they would enter a prompt;
  diffs show bidi and zero-width characters as visible marks.
- Image data never enters history, logs or files Peroun writes.
- Light and dark from existing tokens only (no new hex colours, no new tokens); AA contrast; colour
  never the only signal; WAI-ARIA patterns for menus, comboboxes, dialogs and disclosures; visible
  focus; animation only without `prefers-reduced-motion: reduce`.
- macOS, Windows and Linux; OS-specific code only in `#[cfg]` modules; paths through `Path`; CRLF
  tolerated.
- Synthetic test data only. Tests never run the real agent against the user's configuration; the
  end-to-end checks use a temporary config folder, home and repository and the probe's fake model
  service.
- Each feature task adds one changelog fragment in `changelog.d/` with the name its task file gives.
- Commits: `test(<id>): …`, then `feat(<id>): …`; signed off (`-s`) with the `Co-Authored-By`
  trailer the orchestrator's instructions name; identity MrArnon
  `<max.polyakov.vrn@gmail.com>` only. Never `git stash`, never amend, never `--no-verify`, always
  explicit pathspecs. Full SHAs in task front matter.
- Comments say why, briefly; no task ids in code, comments or test names.

## Review Focus

1. A webview call to `attachment_add_paths` with a path that no native drop held, or a drop used
   a second time → refused, nothing read (P3-T23, `paths_need_a_native_drop`).
2. A PNG named `alpha.txt`, a text file named `beta.png`, an SVG, a 6 MB PNG and a 9000 px GIF →
   sniffed by bytes; the last three refused; `agent_history` holds no image bytes (P3-T23).
3. A file or folder name with a newline, ANSI or U+202E → refused; it never reaches the prompt
   text (P3-T23).
4. Rewind: Cancel in the native dialog runs no rewind; the dialog lists the core's dry run, not a
   list from the webview; a running session refuses (P3-T24, `cancel_rewinds_nothing`).
5. Fork: the new session's mode is the restart rule's, never wider; bypass is never sent
   (P3-T24, `fork_never_widens_the_mode`).
6. A repository whose config sets `core.fsmonitor`, `diff.external` and a textconv driver to a
   marker script → the file list, change list and diff never run it (P3-T25, P3-T26).
7. `git_file_diff` with `../outside.txt`, an absolute path, or a symlink out of the folder →
   refused; a touched file git ignores is listed as ignored and never read (P3-T26).
8. Diff text with `<script>`, ANSI and U+202E → shown as text, with a visible `<U+202E>` mark
   (P3-T34).
9. Stop never sends a queued message; a stopped or failed turn pauses the queue; a turn that
   ends while a request card is pending sends nothing (P3-T31).
10. Shift+Tab with the setting off moves focus out of the message box (P3-T30).
11. The mention list of a repository with an ignored `.env` and a non-repository folder with
    `.secret/` → neither appears (P3-T25).
12. The shell terminal's environment holds none of the nested-session markers and none of a
    profile's values (P3-T27).
13. A task description or summary with ANSI, bidi and 5,000 characters → cleaned and bounded in
    the sidecar (P3-T22).
14. The four lazy chunks are not loaded at start, and initial JS grows by at most 4.2 KiB
    (P3-T38).

## Owner decisions

The owner chose the four groups on 2026-12-25 and delegated every other call. The spec's
[Decisions](../specs/2026-12-25-composer-and-sessions.md#decisions) record each with its reason;
P3-S2's rulings amended the spec, this plan and the task files on 2026-12-25, before the lanes
start ([spike S5](../spikes/s5-composer-probe.md); the spec's
[Amendments from P3-S2](../specs/2026-12-25-composer-and-sessions.md#amendments-from-p3-s2)).

## Lanes

The lanes run in parallel worktrees after P3-T19. No two lanes edit the same file; tasks within a
lane run in the order listed, and `depends_on` records that order and the few waits across lanes.

| Lane | Tasks, in order | Files the lane owns |
| --- | --- | --- |
| 0 — probe and interfaces | P3-S2 → P3-T19 | `docs/spikes/s5-composer-probe.md`, `fixtures/sdk/**`, `app/src-tauri/tests/e2e/fake-model-service.mjs`, `spike/p3c/**` (ignored); then the files P3-T19 lists (types, stubs, registration, slots, `app/ui/lazy-chunks.d/`, `xtask/src/{budget,check}.rs`) |
| A — sidecar | P3-T20 → P3-T21 → P3-T22 | `sidecar/src/**`; tests: new `sidecar/tests/{prompt-content,rewind-fork,tasks}.test.ts` |
| B — core agent | P3-T23 → P3-T24 | `app/src-tauri/src/agent/**`, `app/src-tauri/src/ipc.rs`, `app/src-tauri/src/attachments.rs` (or `attachments/`), `app/src-tauri/Cargo.toml`, `Cargo.lock`; tests: new `app/src-tauri/tests/{attachments,agent_prompt_content,agent_rewind,agent_fork,agent_tasks}.rs`, `app/src-tauri/tests/fake-sidecar.mjs` |
| C — files and changes | P3-T25 → P3-T26 | `crates/peroun-git/src/**`, `crates/peroun-git/tests/{files,changes}.rs`, `app/src-tauri/src/{known_folder,files,changes}.rs`; tests: new `app/src-tauri/tests/{workspace_files,git_changes}.rs` |
| D — shell | P3-T27 (after P3-T25) | `crates/peroun-paths/src/{lib.rs,user_shell.rs}`, `crates/peroun-paths/tests/user_shell.rs`, `app/src-tauri/src/shell.rs`; tests: new `app/src-tauri/tests/shell_terminal.rs` |
| E — message box | P3-T28 → P3-T29 → P3-T30 | `app/ui/src/chat/Composer.tsx`, `app/ui/src/chat/{attachments,mentions}/**`, `app/ui/src/chat/modeCycle.ts`, `app/ui/src/chat/composer-extras.css`, `app/ui/src/workspace/SettingsView.tsx`, `app/ui/lazy-chunks.d/ImagePreview.json`; tests: new `app/ui/tests/composer/**` |
| F — chat | P3-T31 → P3-T32 → P3-T33 | `app/ui/src/chat/{ChatView,MessageList,reducer,sessionStore}.ts(x)`, new `app/ui/src/chat/{QueueList,MessageActions,TasksStrip,TasksSlot}.tsx`, `app/ui/src/chat/queue.ts`, `app/ui/src/chat/tasks/**`, `app/ui/src/chat/chat-extras.css`, `app/ui/lazy-chunks.d/TasksPanel.json`; tests: new `app/ui/tests/{queue,rewind,tasks}/**` |
| G — Changes view | P3-T34 | `app/ui/src/changes/**`; tests: new `app/ui/tests/changes/**` |
| H — session marks | P3-T35 | `app/ui/src/SessionSidebar.tsx`, `app/ui/src/grouping.ts`, `app/ui/src/workspace/{LiveSessions.tsx,sessionMeta.ts}`, `app/ui/src/workspace/session-menu/**`, `app/ui/lazy-chunks.d/SessionMenu.json`; tests: new `app/ui/tests/session-marks/**` |
| I — workspace | P3-T36 → P3-T37 (after P3-T35) | `app/ui/src/workspace/{Workspace,TabStrip,Pane}.tsx`, `app/ui/src/workspace/{store,closedTabs}.ts`, `app/ui/src/keyboard.ts`, `app/src-tauri/src/menu.rs`, `app/ui/lazy-chunks.d/ChangesView.json`; tests: new `app/ui/tests/workspace-3c/**`, `app/src-tauri/tests/menu.rs` |
| — (after the lanes) | P3-T38 | `app/ui/src/demo/**`, `app/ui/tests/demo/**`, `app/src-tauri/tests/e2e_composer.rs`, `docs/verification/plan-3c.md`, `docs/tasks/P2-T16-manual-checks-on-a-real-desktop.md`, `CONTEXT.md`, `docs/architecture.md`, `README.md`, `CHANGELOG.md`, `changelog.d/**`, version files, `docs/tasks/**` front matter |

Each feature task also adds its own `changelog.d/<name>.<kind>.md`; the names differ.

Order: P3-S2 may run while Plan 3b is still in flight (it touches only its own files). P3-T19
starts on `main` after 0.5.1 (P3-T18) and P3-S2. Then every lane starts; lane D waits for P3-T25
(it reuses `known_folder.rs`), and P3-T37 waits for P3-T35 (it uses `sessionMeta.ts`). Each lane
merges after its own final `cargo xtask check` on a rebase onto `main`. P3-T38 starts after all
lanes have merged.

Frozen after P3-T19: `app/ui/src/{api,agent-types}.ts`, `app/ui/src/chat/outgoing.ts` and
`app/src-tauri/src/lib.rs`. A lane that needs a change there reports it, and the orchestrator
makes it on `main` and rebases the lanes.

Cross-lane facts that hold without shared files:

- Every new command exists from P3-T19, answering "Not available yet" until its lane replaces the
  stub; UI lanes test against mocks, so no UI task waits for the core.
- The composer calls `onSend(m)` also while running and keeps its text when `onSend` returns
  `false` (P3-T19); ChatView decides whether to queue (P3-T31). Pending attachments live in the
  composer's own store (`chat/attachments/pending.ts`), so ChatView only sees them in `m`.
- ChatView renders `actions` in its header and calls `onForked(session, draft)` (P3-T19); the
  workspace fills both (P3-T36).
- The Changes slot and the `touchedFiles` placeholder exist from P3-T19; lane G replaces the view
  and the helper, lane I renders the slot and adds the chunk's budget file.
- `sessionMeta.ts` (lane H) is read by lane I in P3-T37 only, which waits for P3-T35.
- `known_folder.rs` is filled by P3-T25; P3-T26 and P3-T27 call it.
- Each lane that adds a lazy chunk adds its `app/ui/lazy-chunks.d/<Name>.json` in the task that
  makes the chunk reachable: `ImagePreview` (P3-T28), `TasksPanel` (P3-T33), `SessionMenu`
  (P3-T35), `ChangesView` (P3-T36).
- The probe's fixtures (`fixtures/sdk/**`) and fake model service are read-only for every lane.
- From the probe: the agent drops a message whose id it has seen, so every send (a retry and a
  queued edit included) gets a new id (lanes B, E, F); a turn the agent starts by itself after a
  background task ends is `running` from P3-T24 on, which the queue (P3-T31) relies on; messages a
  fork inherits have no message actions (P3-T32).

---

### P3-S2: Composer and checkpoints probe (lane 0, first)

Against the installed agent CLI in a temporary config folder, with a local fake model service:
image blocks, message ids, checkpoints and rewind across a resume, fork points, queued input,
mention expansion and task frames; synthetic fixtures; rulings amend the spec, this plan and the
tasks before P3-T19. Done: `docs/spikes/s5-composer-probe.md`, `fixtures/sdk/**` with
`EXPECTED.md`, and the fake model service.

### P3-T19: Interfaces and slots (lane 0, after P3-S2 and 0.5.1)

Types, stubs, registrations and slots for every interface; lazy chunk budgets from
`app/ui/lazy-chunks.d/`; the send button stays beside Stop while running. **Tests:**
`lazy_budgets_come_from_the_folder`, `missing_or_empty_folder_has_no_budgets`,
`bad_budget_file_names_its_path`, `repository_declares_extensions_view`,
`wrappers_invoke_their_commands`, `composer_sends_an_outgoing_message`,
`composer_sends_while_running`, `send_button_is_named_send_when_idle`,
`refused_send_keeps_the_text`.

### P3-T20: Images and message ids in prompts (lane A)

`session/prompt` takes a message id and up to 10 base64 images, checked; the user message carries
image blocks before the text and the id. **Tests:** `text_only_prompt_keeps_its_shape`,
`uuid_is_passed_on`, `bad_uuid_is_refused`, `images_become_blocks_before_text`,
`bad_images_are_refused`, `user_content_helper`, `mock_backend_records_extra`.

### P3-T21: Checkpoints, rewind and fork in the sidecar (lane A)

File checkpoints on at start; `session/rewindFiles` (dry run and real, cleaned and bounded) and
`session/fork` (fork before the message, or nothing before the first). **Tests:**
`checkpoints_are_on`, `dry_run_is_passed_and_mapped`, `real_run_counts_skipped_links`,
`rewind_text_is_cleaned_and_bounded`, `rewind_params_are_checked`, `rewind_errors_hide_sdk_text`,
`fork_before_the_message`, `fork_of_the_first_message_is_empty`, `fork_needs_a_known_message`,
`fork_before_ready_is_refused`, `fork_errors_hide_sdk_text`, `fork_point_helper`.

### P3-T22: Task events, stop and background (lane A)

The four task frames merge into one `task` event per task, cleaned and bounded; stop and background
calls. **Tests:** `started_frame_becomes_a_running_task`, `subagent_is_told_apart`,
`progress_and_notification_merge`, `updated_patch_applies`, `unknown_task_starts_a_record`,
`task_text_is_cleaned_and_bounded`, `oldest_finished_task_goes_first`,
`stop_and_background_are_passed_on`, `task_params_are_checked`, `task_errors_hide_sdk_text`.

### P3-T23: Attachments in the core (lane B)

A per-session attachment store; images sniffed by bytes with header sizes and limits; dropped
paths only from a native drop the core saw; the core's own file dialog; prompts with image blocks,
mentions and a checked message id; history without image data. **Tests:**
`sniffs_each_type_with_its_size`, `names_never_decide_the_type`, `svg_is_not_an_image`,
`limits_on_paste`, `oversized_drop_becomes_a_file`, `pending_limits`, `bad_names_are_refused`,
`paths_need_a_native_drop`, `take_is_all_or_nothing`, `mentions_are_relative_inside_the_folder`,
`message_ids`, `preview_is_a_data_url`, `prompt_passes_uuid_and_images`,
`history_holds_no_image_data`, `text_only_prompt_is_unchanged`, `reused_id_is_refused`.

### P3-T24: Rewind, fork and task commands (lane B)

Rewind after a native confirmation listing the core's dry run; fork with or without a rewind, then
start the fork by the restart mode rule; task stop and background; task events replace each other
in history; a turn the agent starts by itself counts as running. **Tests:**
`cancel_rewinds_nothing`, `consent_lists_the_core_dry_run`,
`rewind_reports_and_records_a_notice`, `skipped_files_are_said`,
`rewind_needs_an_idle_open_session`, `rewind_needs_a_message_of_this_session`,
`resumed_session_rewinds_earlier_messages`, `paths_are_relative_to_the_canonical_folder`,
`nothing_to_rewind_asks_nothing`, `dry_run_refusal_is_unavailable`, `long_file_lists_are_cut`,
`fork_starts_a_resumed_session`, `fork_of_the_first_message_starts_fresh`,
`fork_never_widens_the_mode`, `fork_and_rewind_cancel_forks_nothing`,
`fork_and_rewind_with_nothing_to_rewind_forks`, `fork_needs_an_idle_session`,
`task_calls_pass_through`, `bad_task_ids_are_refused`, `agent_started_turn_is_running`,
`task_events_replace_in_history`.

### P3-T25: Git-aware file list (lane C)

The safe git runner; `ls-files` (tracked plus untracked, not ignored) or a bounded walk; ranking;
the known-folder check; a 15 s cache. **Tests:** `lists_tracked_and_untracked_not_ignored`,
`lists_relative_to_a_subfolder`, `unicode_paths_stay_whole`, `hooks_and_fsmonitor_never_run`,
`walks_a_plain_folder`, `walk_limits`, `symlinks_are_not_followed`,
`slow_or_noisy_git_is_stopped`, `rank_tiers`, `rank_with_a_slash_and_an_at`, `rank_empty_query`,
`rank_limit_is_clamped`, `unknown_folders_are_refused`, `cache_reuses_within_its_ttl`,
`load_errors_are_not_cached`.

### P3-T26: Working-tree changes (lane C)

Status and counts against the last commit (or the empty tree), paths kept inside the folder and
literal, ignored files never read, hunks parsed, no repository program run. **Tests:**
`statuses_and_counts`, `paths_filter_and_ignored`, `paths_must_stay_inside`,
`glob_characters_are_literal`, `repository_without_commits`, `not_a_repository`,
`relative_to_a_subfolder`, `diff_hunks`, `untracked_and_binary`, `large_diffs_are_marked`,
`repository_programs_never_run`, `parse_patch_fixture`, `dto_shapes`, `errors_are_fixed_phrases`.

### P3-T27: Shell terminal (lane D, after P3-T25)

The user's shell per system, in a known folder or the home folder, through the PTY hub, with no
added variables. **Tests:** `unix_uses_the_shell_variable`, `unix_falls_back_to_sh`,
`windows_prefers_pwsh`, `spec_for_a_known_folder`, `unknown_folder_is_refused`,
`no_folder_means_home`, `spec_adds_no_variables`, `shell_starts_in_the_folder`.

### P3-T28: Attachments in the message box (lane E)

Attach button, paste and native drop; chips with remove; ten a message; refusals as fixed phrases;
the lazy image preview. **Tests:** `attach_button_adds_picked_files`,
`paste_of_an_image_attaches_it`, `paste_of_text_stays_text`, `chips_show_names_thumbnails_and_remove`,
`refusals_are_announced`, `ten_attachments_a_message`, `send_carries_attachments_and_clears`,
`chips_survive_a_remount`, `closed_session_clears_chips`, `names_are_inert`, `helpers`,
`drop_inside_the_box_attaches`, `drop_outside_does_nothing`, `outline_while_files_are_over`,
`only_the_box_under_the_drop_takes_it`, `listener_is_removed_on_unmount`,
`preview_opens_and_returns_focus`, `focus_stays_in_the_preview`, `preview_is_lazy`.

### P3-T29: Mention picker (lane E)

`@` opens a debounced, newest-answer-wins picker over the session's folder; keys and insertion with
quoting. **Tests:** `token_at_start_or_after_space`, `mention_text`, `insert_replaces_the_token`,
`typing_at_asks_the_core`, `matches_show_as_options`, `keys_move_and_insert`,
`escape_closes_until_the_token_changes`, `pointer_inserts`, `stale_answers_are_ignored`,
`no_cwd_or_failure_stays_quiet`, `truncated_answer_says_more`, `combobox_attributes`,
`slash_and_mentions_never_both_open`, `paths_are_inert`.

### P3-T30: Shift+Tab cycles the mode (lane E)

Shift+Tab in the message box moves to the next mode and announces it; a setting turns it off.
**Tests:** `next_mode_order`, `shift_tab_sets_the_next_mode`, `other_keys_and_modifiers_do_nothing`,
`lists_open_keep_shift_tab`, `no_mode_or_disabled_does_nothing`, `live_region_mounted_empty`,
`setting_is_on_by_default`, `turning_it_off_restores_focus_move`,
`storage_failure_keeps_the_choice`.

### P3-T31: Queued messages (lane F)

Sending while running queues (at most 10); edit and remove; the next goes when a turn ends well;
a stopped or failed turn pauses; a restart carries the queue, paused. **Tests:**
`enqueue_until_full`, `take_edit_remove`, `move_pauses`, `last_turn_in_state`,
`send_while_running_queues`, `next_goes_when_the_turn_ends`, `order_is_kept`,
`pending_request_holds_the_queue`, `stop_pauses_and_sends_nothing`, `edit_and_remove`,
`full_queue_keeps_the_text`, `idle_with_a_queue_appends`, `closed_session_sends_nothing`,
`queued_text_is_inert`.

### P3-T32: Rewind and fork from a message (lane F)

User items keep their id and what they carried; a message actions menu rewinds, forks or both,
with availability by state. **Tests:** `prompt_fields_reach_the_item`,
`attachments_show_under_the_text`, `history_items_show_names_only`, `send_records_what_went`,
`actions_only_on_messages_with_ids`, `menu_keys`, `rewind_calls_the_core`, `cancel_adds_nothing`,
`fork_hands_over_the_session_and_text`, `running_and_closed_disable`, `busy_while_in_flight`,
`failure_becomes_a_notice`.

### P3-T33: Tasks panel (lane F)

Tasks merge by id; a strip counts them; the lazy panel shows status, kind, numbers and summary,
with Stop, Move to background and Clear finished. **Tests:** `task_events_merge_by_id`,
`clear_finished_keeps_active`, `format_helpers`, `strip_counts_tasks`,
`strip_discloses_the_panel`, `rows_show_status_kind_and_numbers`, `stop_and_background`,
`failures_are_said`, `clear_finished`, `long_summary_is_folded`, `task_text_is_inert`,
`panel_is_lazy`.

### P3-T34: Changes view (lane G)

Touched files from the session's edit tools; this session's files or the whole folder; status rows;
hunks in the chat's diff style with word marks; visible hidden characters; Open. **Tests:**
`edit_tools_give_paths`, `windows_paths`, `bad_inputs_are_skipped`,
`bidi_and_zero_width_are_marked`, `tabs_and_plain_text_stay`, `markup_is_text`,
`session_scope_asks_for_touched_files`, `folder_scope_asks_for_everything`,
`rows_show_status_path_and_counts`, `first_file_is_shown`, `hunks_render_with_numbers_and_marks`,
`binary_and_large`, `ignored_and_unchanged`, `not_a_repository`, `no_touched_files`,
`refresh_after_a_turn`, `open_uses_the_system_app`, `errors_are_shown`, `diff_text_is_inert`.

### P3-T35: Session marks and filter (lane H)

Marks in the webview's storage; the lazy row menu and rename dialog; Pinned group, unread,
archive; the status filter; search by custom name. **Tests:** `marks_round_trip`,
`empty_entries_are_removed`, `names_are_cleaned_and_cut`, `oldest_unpinned_go_first`,
`storage_failures_keep_memory`, `display_name_rule`, `subscribers_and_other_windows`,
`context_menu_opens_on_a_row`, `pin_moves_the_row_to_pinned`, `rename_shows_everywhere`,
`unread_is_shown_and_cleared`, `archive_hides_the_row`, `live_rows_without_an_id_have_no_menu`,
`names_are_inert`, `filter_menu_lists_choices`, `filters_by_marks`, `filters_by_live_state`,
`empty_filter_says_so`, `filter_is_kept`, `search_matches_custom_names`.

### P3-T36: Changes, terminal and fork tabs (lane I)

Header actions "Changes" and "Terminal"; the Changes tab beside its chat; a shell terminal tab; a
forked session's tab with its draft. **Tests:** `changes_button_counts_files`,
`changes_opens_beside_the_chat`, `changes_tab_renders_the_slot`, `changes_tabs_are_not_saved`,
`terminal_opens_in_the_folder`, `terminal_failure_shows_in_the_pane`,
`fork_opens_beside_with_the_draft`, `fork_records_the_mode`.

### P3-T37: Keys, reopened tabs and session names (lane I, after P3-T35)

Five keys and menu items; a stack of ten closed tabs; custom names in tabs; unread set out of view
and cleared when shown; live states for the sidebar filter. **Tests:** `new_actions_on_mac`,
`new_actions_elsewhere`, `layouts`, `old_rules_hold`, `labels`, `next_and_previous_session_wrap`,
`focus_message_box`, `new_terminal_uses_the_chat_folder`, `terminal_keeps_its_keys`,
`closed_chat_resumes`, `closed_transcript_reopens`, `stack_is_bounded_and_skips_terminals`,
`live_session_gets_its_tab_back`, `tabs_show_custom_names`, `finished_out_of_view_marks_unread`,
`visible_finish_stays_read`, `live_states_reach_the_sidebar`, Rust
`menu_has_action_items_with_accelerators` (extended).

### P3-T38: Verification and 0.6.0 (after the lanes)

- [ ] Gates on merged `main`; bundle table against 0.5.1.
- [ ] `e2e_composer.rs` with the fake model service: image, mention, rewind, fork, task stop.
- [ ] Demo scenes; Playwright at three sizes in both themes; lazy chunks not loaded at start;
  findings fixed in one wave.
- [ ] `docs/verification/plan-3c.md`; P2-T16 manual checks; `CONTEXT.md`, architecture, README.
- [ ] Changelog; version 0.6.0; push, tag `v0.6.0`, release workflow, tap, bucket, README links.

## Deferred

- Comments on diff lines sent back to the agent, and per-hunk accept or reject (with the Plan 4
  code viewer, which also replaces "Open" in the Changes view).
- Line-range pickers, `@terminal` and browser mentions; PDF and document blocks.
- Custom session groups, automatic archiving, deleting history.
- Rewinding the conversation in place; continuing an interrupted turn after a reload; keeping the
  queue across a reload.
- A shortcut sheet, next and previous prompt keys, quote reply, side questions; copy, export and
  search within a chat; usage and rate limits (the next tier of the 2026-12-25 research).
- Mode colours: Plan 3d (`docs/plans/plan-3d-mode-colours.md`), right after 0.6.0.
