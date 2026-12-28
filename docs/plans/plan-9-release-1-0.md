# Release 1.0 Implementation Plan (Plan 9)

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development to
> implement this plan task by task, with the blind-test protocol. Each task's status and its full
> detail live in `docs/tasks/<id>-<slug>.md`; this plan carries the rules shared by all of them.

**Goal:** fix the seven bugs the owner found in 0.12.0 at their causes, build the eight things
they asked for, take in the cheap leftovers, and release Plan 4b and Plan 9 together as **1.0.0**
after one full test round.

**Architecture:** the sidecar keeps options asked before the agent answers, applies a late settings
answer and knows the agent's workflow and monitor tasks. The core gains `outside.rs` (files from
outside, with a claim log), `open_with.rs` (the system's app chooser; its Windows half in
`peroun-winproc`), a repository flag on folder entries and a file's own repository in
`viewer/read.rs`. The app's config stops the framework from adding a style nonce and declares the
viewer's document types. The UI changes in place (message box, tool rows, tasks bar, search,
controls, context line, notifications setting, pane dividers) and adds lazy chunks for the tree
drag, the in-window notices, the open-with menu and the outside-open handler; a three-call module
replaces the window module in the first chunk to make room.

**Tech stack:** as before; no new dependency, crate feature or licence.

**Spec:** `docs/specs/2027-01-04-release-1-0.md` (decided under the owner's delegation, with its
[Research](../specs/2027-01-04-release-1-0.md#research) giving each bug's cause,
[Decisions](../specs/2027-01-04-release-1-0.md#decisions) and
[Limits](../specs/2027-01-04-release-1-0.md#limits)). Plan 4b's spec
`docs/specs/2026-12-31-viewers-follow-up.md` holds for its part; its release task P4-T37 is
superseded by P9-T16.

## Global Constraints

The Global Constraints of Plans 1 to 8b hold unchanged, plus:

- **Initial JS: no net growth.** The cap is the first chunk of `lane/p4b-int` as P9-S1 M1 measures
  it by the gate's measure (173,447 B at the design), and never more than the gate less 256 B
  (173,824 B). P9-T02 makes the room (the window module out, spec R9) and the lanes spend at most
  their allowance on top of P9-T02's measure: A 900 B, B 150 B, C 50 B, D 700 B, E 250 B, F 50 B.
  A lane that needs more reports it; the orchestrator moves the next candidate (the Markdown
  syntax extensions) on `main`.
- Lazy chunks and budgets (gzip -9; P9-T02 adds or raises each budget file): `treeDrag` 3 KiB
  (new), `NoticeSlot` 2 KiB (new), `openWith` 2 KiB (new), `outside` 1 KiB (new), `notify` 2 KiB
  (from 1), `ExplorerPanel` 7 KiB (from 6), `SettingsView` 5 KiB (from 4); `EditorView` 16 KiB,
  `TasksPanel` 6 KiB, `SearchPanel` 5 KiB, `TranscriptView` 2 KiB and `CodeView` 18 KiB unchanged.
- The page's script policy and nonces do not change; only the style rule stops being modified
  (spec Decision 4).
- Files from outside and "Open with…" go through the viewer's grants: a path from outside is
  granted only after the log holds and claims it; "Open with…" opens only a file the viewer may
  show or one inside a known folder.
- Tests never show a notification, a dialog or another application, never run `open`, and never
  read the owner's home, config, keychain or notification settings: the notifier, the chooser and
  the window are fakes; the macOS `open` arguments are built and compared.
- Only P9-S1 runs the installed agent, with a temporary home and config folder, a made-up key and
  the fake model service on `127.0.0.1` (Plan 8's P8-S1 rules); no paid model is reached.
- Windows-only tests are `#[cfg(windows)]`, built by `cargo xtask windows-check` on the Mac and run
  on the hosted Windows runner; their results go in the verification record.
- No lane edits a file the "Frozen after P9-T02" list names, nor a file another lane owns.
- Each feature task adds the changelog fragment its task file names.
- Commits: `test(<id>): …`, then `feat(<id>): …`; signed off (`-s`) with the `Co-Authored-By`
  trailer the orchestrator's instructions name; identity MrArnon `<max.polyakov.vrn@gmail.com>`
  only. Never `git stash`, never amend, never `--no-verify` (test authors in sparse trees excepted),
  always explicit pathspecs. Full SHAs in task front matter.
- Comments say why, briefly; no task ids in code, comments or test names.
- Hosted runners are slow: every timing assertion allows at least five times the measured time, and
  none is under 2 s, except the limits under test, which use injected clocks (the pending options,
  the start note, the notice and the test delay).
- The owner's window rule holds for every check: no app window, no visible browser, no `open -a`,
  no built app binary run; browser checks headless; anything needing a real desktop is a P2-T16
  row.

## Review Focus

1. Each bug is fixed at its cause and a test shows the cause: the late options and settings (P9-T03
   `options_asked_before_the_answer_apply_after_it`, `a_late_settings_answer_counts`,
   `pills_show_before_the_agent_answers`); slash parts (P9-T04
   `plugin_commands_match_by_their_own_name`); the toolbar row (P9-T04
   `toolbar_is_one_row_at_every_width`, in the browser checks too); the include field (P9-T08
   `include_field_is_one_line_and_empty`); the page policy (P9-T13
   `page_policy_keeps_inline_styles`); a file's own repository (P9-T09
   `nested_repository_files_use_their_own_repository`); the controls (P9-T08
   `no_bare_control_keeps_the_browser_look`, and the release round's check).
2. A path from outside is granted only once the system or a launch named it, and only once (P9-T13
   `unrecorded_paths_are_refused`, `a_path_is_claimed_once`, `outside_log_is_capped`); folders and
   non-files never open (`folders_from_outside_get_the_notice`).
3. "Open with…" opens only what the viewer may show, never through a shell, and a cancel does
   nothing (P9-T14 `open_with_refuses_paths_outside_the_grants`, `mac_open_args_have_no_shell`,
   `cancelled_pick_opens_nothing`; Windows `open_with_dialog_gets_the_plain_path` on the runner).
4. A pending option is the owner's last pick and nothing else: one per kind, `bypassPermissions`
   refused before it is kept, no level sent unasked (P9-T03 `the_last_pick_wins`,
   `bypass_is_refused_before_queueing`, `nothing_is_sent_unasked`).
5. The script policy is unchanged (P9-T13 `script_policy_is_unchanged`).
6. Tool details are folded for every tool name, permission cards excepted (P9-T05
   `every_tool_starts_folded`, `permission_cards_keep_their_diff`).
7. Notifications follow the rule over focus, visibility and the setting, and carry no chat text
   (P9-T15 `notify_rule_by_focus_visibility_and_setting`, `notices_carry_the_state_only`).
8. Drags do only what their label says (P9-T11 `drop_labels_match_the_action`,
   `shift_inserts_a_mention`, `folders_do_not_open_in_a_pane`).
9. Divider and keyboard sizing keep every pane at 280 px or more and are saved (P9-T10
   `panes_keep_their_minimum`, `divider_keys`, `sizes_round_trip_through_the_layout`).
10. Every new limit is a named constant tested at N and N + 1 (P9-T02
    `release_limits_match_the_spec`, and each task's cap tests).
11. Nothing new loads at start and initial JS ends within the cap (P9-T02
    `window_calls_leave_the_first_chunk`, `new_slots_are_lazy`; P9-T16's fresh-load check and bundle
    table).
12. Plan 4b's own Review Focus holds in the release round (its plan's list, checked again by
    P9-T16).

## Owner decisions

The owner decided on 2026-12-28: 1.0.0 next, unsigned; one combined plan with Plan 4b and one
test round; Plans 5b and 6b after 1.0.0; build and release without stopping; the README and its
screenshots checked. Every other call is the coordinator's under that delegation, recorded in the
spec's [Decisions](../specs/2027-01-04-release-1-0.md#decisions); its
[Not in this plan](../specs/2027-01-04-release-1-0.md#not-in-this-plan) names what moves to
`P9-T17` with the condition that brings each back. P9-S1's rulings amend the spec, this plan and
the task files before the lanes start.

## Lanes

The lanes run in parallel worktrees after P9-T02. No two lanes edit the same file; tasks within a
lane run in the order listed, and `depends_on` records that order.

| Lane | Tasks, in order | Files the lane owns |
| --- | --- | --- |
| 0 — probe and interfaces | P9-S1 → P9-T02 | `docs/spikes/s12-release-1-0-probe.md`, `fixtures/release-1-0/**`, `spike/p9/**` (ignored); then the files P9-T02 lists |
| A — the agent's options and the message box | P9-T03 → P9-T04 | `sidecar/src/claude/{backend,settings}.ts`; `app/ui/src/chat/{Composer,ChatView,ContextBar}.tsx`, `chat/{reducer,values,slashMatch,modelCache}.ts`, `chat/{composer-extras,context-bar}.css`; tests: new `sidecar/tests/{pending-options,late-settings}.test.ts`, `app/ui/tests/{p9-start,p9-composer}/**`; deletes `app/ui/tests/interfaces-9/lane-a.test.ts` |
| B — tool rows and tasks | P9-T05 → P9-T06 | `app/ui/src/chat/{ToolCard,ToolGroup,TasksSlot,TasksStrip}.tsx`, `chat/tool-card.css`, `chat/tasks/**`, `sidecar/src/claude/tasks.ts`; tests: new `app/ui/tests/{p9-tools,p9-tasks}/**`, `sidecar/tests/task-kinds.test.ts`; deletes `app/ui/tests/interfaces-9/lane-b.test.ts` |
| C — editor, search, controls and a file's repository | P9-T07 → P9-T08 → P9-T09 | `app/ui/src/editor/**`, `app/ui/src/search/**`, `app/ui/src/ui/controls.css`, `app/ui/src/TranscriptView.tsx`, `app/ui/src/viewer/code/{CodeView.tsx,changes/**}`, `app/src-tauri/src/viewer/{read,hunks}.rs`; tests: new `app/ui/tests/{p9-find,p9-controls,p9-new-files}/**`, `app/src-tauri/tests/own_repository.rs`; deletes `app/ui/tests/interfaces-9/lane-c.test.ts` |
| D — panes, tree drag and nested repositories | P9-T10 → P9-T11 → P9-T12 | `app/ui/src/workspace/{store.ts,panes.css}`, `app/ui/src/workspace/panes/**`, `app/ui/src/workspace/treeDrag/**`, `app/ui/src/chat/treeDrop.ts`, `app/ui/src/explorer/**`, `app/src-tauri/src/editor/tree.rs`; tests: new `app/ui/tests/{p9-panes,p9-tree-drag,p9-nested}/**`, `app/src-tauri/tests/tree_repositories.rs`; deletes `app/ui/tests/interfaces-9/lane-d.test.ts` |
| E — the page policy, files from outside and Open with | P9-T13 → P9-T14 | `app/src-tauri/tauri.conf.json`, `app/src-tauri/src/{outside,open_with}.rs`, `crates/peroun-winproc/src/open_with.rs`, `app/ui/src/workspace/outside.ts`, `app/ui/src/ui/openWith.ts`, `app/ui/src/chat/FileLink.tsx`, `app/ui/src/viewer/header/**`; tests: new `app/src-tauri/tests/{page_policy,outside_files,open_with}.rs`, `crates/peroun-winproc/tests/open_with.rs`, `app/ui/tests/{p9-outside,p9-open-with}/**`; deletes `app/src-tauri/tests/stubs_9_e.rs` and `app/ui/tests/interfaces-9/lane-e.test.ts` |
| F — notifications | P9-T15 | `app/ui/src/notify.ts`, `app/ui/src/workspace/{attention.ts,SettingsView.tsx}`, `app/ui/src/workspace/toast/**`; tests: new `app/ui/tests/p9-notify/**`; deletes `app/ui/tests/interfaces-9/lane-f.test.ts` |
| — (after the lanes) | P9-T16 | `app/src-tauri/tests/release_end_to_end.rs`, `app/ui/src/demo/**`, `app/ui/tests/demo/**`, `docs/verification/{plan-4b,plan-9}.md`, `docs/tasks/P2-T16-manual-checks-on-a-real-desktop.md`, `CONTEXT.md`, `docs/architecture.md`, `README.md`, `docs/images/**`, `CHANGELOG.md`, `changelog.d/**`, version files, `docs/tasks/**` front matter |

Each feature task also adds its own `changelog.d/<name>.<kind>.md`; the names differ.

P9-T02 creates one stub test file per lane that fills stubs
(`app/ui/tests/interfaces-9/lane-{a..f}.test.ts`, `app/src-tauri/tests/stubs_9_e.rs`). Each belongs
to its lane: the lane's first test author deletes it in the `test(<id>)` commit, before any stub is
filled.

Order: P9-S1 starts on `lane/p4b-int` (Plan 4b built and verified, not tagged); P9-T02 after
P9-S1. Then lanes A to F start at once. Each lane merges after its own final `cargo xtask check` on
a rebase onto the integration branch. P9-T16 starts after all lanes have merged, on the integration
branch, which then becomes `main`.

Frozen after P9-T02: `app/src-tauri/src/{lib,state}.rs`, `app/src-tauri/src/editor/mod.rs`,
`app/src-tauri/src/viewer/mod.rs`, `app/src-tauri/capabilities/**`,
`app/ui/src/{api,agent-types,releaseLimits,theme}.ts`, `app/ui/src/main.tsx`, `app/ui/src/App.css`,
`app/ui/src/ui/windowCalls.ts`, `app/ui/src/workspace/Workspace.tsx`,
`app/ui/src/viewer/openFile.ts`, `app/ui/src/viewer/ViewerView.tsx`,
`app/ui/src/workspace/Pane.tsx`, `sidecar/src/{protocol,server,backend}.ts`,
`sidecar/src/claude/limits.ts`, `fixtures/release-1-0/**`, `xtask/src/check.rs`, every `Cargo.toml`,
`Cargo.lock`, every `package.json`, `package-lock.json`, `deny.toml`, `typos.toml`,
`THIRD_PARTY_NOTICES.md` and every lazy-chunk budget file. A lane that needs a change there reports
it, and the orchestrator makes it on the integration branch and rebases the lanes.

Cross-lane facts that hold without shared files:

- Every new IPC command exists from P9-T02, registered in `lib.rs`, and answers `NOT_AVAILABLE`
  until lane E replaces the stub; the UI lanes test against mocks of `api.ts`.
- P9-T02 wires every call another lane's stub answers, so no lane edits a caller:
  - `Composer.tsx` calls `useTreeDrop(area, { sessionKey, cwd, onAttach, onInsert })`, with
    `onAttach(paths)` as the attach button's path and `onInsert(text)` inserting at the caret (lane
    A keeps the call; lane D fills `chat/treeDrop.ts`);
  - `Workspace.tsx` lays the panes with `paneColumns(sizes)`, renders `PaneDividers` between them
    and dispatches the store's `resizePanes` (lane D); calls `startOutsideOpen` in an effect with
    `show(file)` opening a `ViewerFile` in the focused pane and `notice(text)` (lane E); renders
    `NoticeSlot` with `onShow(sessionKey)` focusing the session's tab (lane F); honours
    `OpenFileOptions.pane`;
  - `explorer/ExplorerPanel.tsx`'s menu appends `openWithChoices(path)` after "Open in default app"
    (lane D keeps the call; lane E fills `ui/openWith.ts`);
  - `ViewerView.tsx` passes the viewer's file to `viewer/header/Header.tsx`, which lane E owns;
  - `theme.ts` and `notify.ts` call `ui/windowCalls.ts` (real in P9-T02);
  - `lib.rs` records the first launch's arguments in `setup`, a second launch's arguments and folder
    in the single-instance callback, and `RunEvent::Opened` URLs on macOS, through
    `outside::paths_from_args`, `paths_from_urls` and `OutsideLog::record` (stubs until lane E),
    then emits `outside-files`;
  - the sidecar's `server.ts` answers `session/setMode`, `setModel` and `setEffort` with what the
    backend's method returns (`{ queued: false }` until lane A).
- P9-T02 moves CSS out of `App.css` byte for byte, in order, so each lane owns its rules: the
  composer toolbar, pills, send and stop rules into `chat/composer-extras.css` (lane A), the tool
  card rules into `chat/tool-card.css` (lane B), the `.panes` and `.pane` rules into
  `workspace/panes.css` (lane D); the browser check of the `chat` and `empty` scenes is pixel-equal
  before and after.
- P9-T02 makes real and tested: `ui/windowCalls.ts`; `FolderEntry.repo` (always `false` until lane
  D); `Pane.size` and `Layout` sizes with equal weights (lane D adds split and close rules);
  `TaskInfo`'s new fields with their defaults in `tasks.ts`'s blank task (lane B maps them); the
  `optionsQueued` event type (lane A handles it); `releaseLimits.ts`, `sidecar/src/claude/limits.ts`
  and the Rust constants.
- `fixtures/release-1-0/**` (P9-S1: the agent's command list for a synthetic plugin, task frames of
  every type, the start timings) is read-only for every lane; a fixture a lane needs and lacks is
  reported, and the orchestrator adds it.

## Shared files

- `app/ui/src/chat/Composer.tsx` is lane A's; lane D's tree drop reaches it only through the
  `useTreeDrop` call P9-T02 wires.
- `app/ui/src/explorer/ContextMenu.tsx` (lane D's) is read and called by lane E for the chat link
  menu, never edited by it.
- Release files: `CHANGELOG.md`, `changelog.d/**`, version files, `README.md`, `docs/images/**`,
  `CONTEXT.md`, `docs/architecture.md`, `docs/tasks/README.md` (the progress table `cargo xtask
  tasks` writes), `docs/tasks/P2-T16-manual-checks-on-a-real-desktop.md`, `app/ui/src/demo/**` and
  `app/ui/tests/demo/**` (new scene ids only, prefixed `p9-`): P9-T16 only.

---

### P9-S1: Release 1.0 probe (lane 0, first)

Measurements first: the first chunk on `lane/p4b-int` and with the window calls replaced in a
scratch build, the lanes' allowances confirmed (M1); today's lazy chunks for the budgets (M2). Then,
with the installed agent run only with a temporary home and config folder, a made-up key and the
fake model service: the agent's answers before the first turn with no hooks, a 6 s and a 40 s start
hook (E1); the command names for a synthetic plugin's command and skill (E2); task frames for a
background shell, a subagent, a workflow and a monitor (E3). Then reads: the framework's served page
policy with and without the style setting, through a test (E4); the macOS notification library's
delegate (E5); the open-file inputs on each system, the installer's association entries and the
Linux desktop file's `Exec` line (E6); the capabilities the three window calls need (E7); the
window's drop handler and the webview's drag events (E8); real-desktop rows to P2-T16 (E9). Done:
the spike document, the fixtures with their README, the rulings applied.

### P9-T02: Interfaces and room (lane 0, after P9-S1)

The window calls, the CSS moves, every new type, constant, command registration, stub, slot, wire
and budget; the stub test files. **Tests:** `release_limits_match_the_spec` (three),
`window_calls_invoke_the_window_commands`, `window_calls_leave_the_first_chunk`,
`new_commands_are_registered`, `new_wrappers_invoke_their_commands`, `new_slots_are_lazy`,
`folder_entries_carry_repo`, `layout_reads_sizes_or_equal_weights`, `open_file_takes_a_pane`,
`set_option_answers_pass_through`, `task_info_defaults`, `moved_css_keeps_its_order`, and the
per-lane stub tests, which their lanes delete.

### P9-T03: The agent's options before the first turn (lane A)

Pending options in the sidecar, the late settings answer, pills at once from the last known list,
"Starting the agent…". **Tests:** `options_asked_before_the_answer_apply_after_it`,
`the_last_pick_wins`, `bypass_is_refused_before_queueing`, `nothing_is_sent_unasked`,
`a_failed_pending_option_is_a_notice`, `after_the_answer_calls_go_straight_through`,
`a_late_settings_answer_counts`, `an_answer_past_the_late_limit_is_dropped`,
`pills_show_before_the_agent_answers`, `last_known_models_are_kept_per_agent_and_profile`,
`model_cache_caps`, `a_pick_before_the_answer_says_it_waits`, `starting_note_after_one_second`.

### P9-T04: The message box's row, slash commands and the context line (lane A)

**Tests:** `plugin_commands_match_by_their_own_name`, `prefix_ranks_before_parts_before_contains`,
`matching_ignores_case_and_keeps_the_agent_order`, `slash_rows_are_capped`,
`toolbar_is_one_row_at_every_width`, `narrow_boxes_hide_suffixes_not_names`,
`context_label_shows_the_percentage`, `context_tooltip_names_the_tokens`.

### P9-T05: Tool details folded (lane B)

**Tests:** `every_tool_starts_folded`, `file_changes_show_their_counts_folded`,
`opening_a_file_change_loads_its_diff`, `permission_cards_keep_their_diff`,
`groups_stay_folded`.

### P9-T06: The background tasks bar (lane B)

**Tests:** `workflow_and_monitor_tasks_have_their_kind`, `ambient_tasks_do_not_count`,
`unknown_types_keep_their_word`, `bar_shows_running_chips_newest_first`, `chips_are_capped`,
`a_chip_opens_the_panel_at_its_task`, `times_tick_from_the_reported_duration`,
`finished_count_and_clear`, `the_strip_shows_until_the_chunk_loads`.

### P9-T07: The editor's find bar (lane C)

**Tests:** `find_bar_is_peroun_s_own`, `find_bar_keys_match_the_library`, `toggles_set_the_query`,
`match_count_reads_n_of_m`, `replace_row_only_in_edit_mode`, `find_bar_controls_are_named`,
`find_bar_uses_tokens_in_both_themes`.

### P9-T08: The search field, controls and the transcript buttons (lane C)

**Tests:** `include_field_is_one_line_and_empty`, `include_placeholder_is_an_example`,
`no_bare_control_keeps_the_browser_look`, `aria_disabled_looks_disabled`,
`transcript_buttons_use_the_app_style`.

### P9-T09: A file's own repository and new files (lane C)

**Tests:** `nested_repository_files_use_their_own_repository`,
`files_without_a_nested_repository_keep_the_root`, `own_repository_stays_inside_the_root`,
`new_files_show_as_themselves`, `tracked_files_without_changes_keep_the_line`,
`reject_uses_the_file_s_repository`.

### P9-T10: Resizable panes (lane D)

**Tests:** `dividers_between_panes`, `dragging_moves_the_line`, `panes_keep_their_minimum`,
`divider_keys`, `double_click_and_enter_make_equal`, `split_halves_the_source_pane`,
`close_gives_the_weight_to_the_neighbour`, `sizes_round_trip_through_the_layout`,
`divider_is_a_named_separator`.

### P9-T11: Drag from the file tree (lane D)

**Tests:** `a_press_that_moves_starts_a_drag`, `a_click_still_opens`,
`drop_labels_match_the_action`, `dropping_on_a_message_box_attaches`, `shift_inserts_a_mention`,
`paths_outside_the_session_insert_whole`, `dropping_on_a_pane_opens_there`,
`folders_do_not_open_in_a_pane`, `escape_cancels`, `the_drag_chunk_loads_on_press`.

### P9-T12: Nested repositories in the tree (lane D)

**Tests:** `folders_holding_git_are_marked_repo`, `nested_repositories_take_no_outer_marks`,
`expanding_a_nested_repository_asks_its_status`, `nested_status_is_capped`,
`a_capped_repository_says_so`.

### P9-T13: The page policy and files from outside (lane E)

**Tests:** `page_policy_keeps_inline_styles`, `script_policy_is_unchanged`,
`file_types_are_declared_as_viewer_alternate`, `args_keep_existing_files_only`,
`relative_args_use_the_launch_folder`, `urls_keep_file_urls_only`, `outside_log_is_capped`,
`unrecorded_paths_are_refused`, `a_path_is_claimed_once`, `outside_files_are_their_own_root`,
`folders_from_outside_get_the_notice`, `batches_open_twenty_and_name_the_rest`,
`take_drains_the_log`; on the hosted Windows runner `windows_args_with_drive_and_unc_paths`.

### P9-T14: Open with (lane E)

**Tests:** `open_with_refuses_paths_outside_the_grants`, `mac_open_args_have_no_shell`,
`cancelled_pick_opens_nothing`, `linux_answers_unsupported`, `link_menu_offers_the_choices`,
`link_menu_keys`, `tree_and_header_offer_open_with`, `open_with_hidden_where_unsupported`; on the
hosted Windows runner `open_with_dialog_gets_the_plain_path`.

### P9-T15: Notifications (lane F)

**Tests:** `notify_rule_by_focus_visibility_and_setting`, `in_front_setting_is_off_by_default`,
`in_front_sends_a_notice_too`, `notices_carry_the_state_only`, `notices_are_capped_and_expire`,
`show_focuses_the_session`, `test_waits_with_a_countdown`, `test_cancel_sends_nothing`,
`test_sends_at_once_with_the_in_front_setting`, `macos_result_line_explains_the_list`.

### P9-T16: Verification and 1.0.0 (after the lanes)

- [ ] Gates on the merged branch; Plan 4b's cross-lane tests and Plan 9's
  (`outside_file_opens_end_to_end`, `nested_repository_diff_end_to_end`,
  `tree_drop_attaches_end_to_end`, and on the hosted Windows runner
  `windows_outside_args_end_to_end`); bundle and binary tables against 0.12.0.
- [ ] Plan 4b's demo scenes and Plan 9's (`p9-*`); headless checks at three sizes in both themes,
  served with the app's page policy; no bare control; no new chunk at start; no request outside the
  app; findings fixed in one wave.
- [ ] README checked against the app, its stale screenshots taken again from the demo, headless.
- [ ] `docs/verification/plan-4b.md` completed, `docs/verification/plan-9.md`; P2-T16 lists for both
  plans; `CONTEXT.md`, architecture.
- [ ] Changelog `[1.0.0]`; version 1.0.0; push, tag `v1.0.0`, release workflow, tap, bucket, README
  links. P4-T37 and its umbrella P4-T20 done with Plan 9's tasks.

## Deferred

`P9-T17` (planned): the spec's Not in this plan (the macOS banner while Peroun is in front, "Open
with…" on Linux, folders from outside, a tasks count for all sessions) and its What is left. Plans
5b (`P5-T20`) and 6b (`P6-T14`) follow 1.0.0; `P4-T38` and `P8-T27` keep their rows.
