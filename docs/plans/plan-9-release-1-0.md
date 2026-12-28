# Release 1.0 Implementation Plan (Plan 9)

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development to
> implement this plan task by task, with the blind-test protocol. Each task's status and its full
> detail live in `docs/tasks/<id>-<slug>.md`; this plan carries the rules shared by all of them.

**Goal:** fix the seven bugs the owner found in 0.12.0 at their causes, build the eight things
they asked for, take in the cheap leftovers, and release Plan 4b and Plan 9 together as **1.0.0**
after one full test round, under the owner's release rule.

**Architecture:** the sidecar keeps options asked before the agent answers, holds a message sent
meanwhile behind them, applies a late settings answer and knows the agent's workflow and monitor
tasks. The core gains `outside.rs` (files from outside, with a claim log managed before `setup`),
`open_with.rs` (the system's app chooser by viewer id; its Windows half in `peroun-winproc`),
`attachments/tree.rs` (attaches from the tree inside known folders), a repository flag on folder
entries and a file's own repository in `viewer/read.rs`. The app's config stops the framework from
adding a style nonce; macOS declares the viewer's types, Windows registers "Open with" entries
through installer hooks, Linux declares none. The UI changes in place (message box, tool rows,
tasks bar, search, controls, context line, notifications setting) and adds lazy chunks for the pane
dividers, the tree drag, the in-window notices, the open-with menu and the outside-open handler; a
three-call module replaces the window module in the first chunk to make room.

**Tech stack:** as before; no new dependency, crate feature or licence.

**Base:** local `main` at `26bf67d5` (0.12.0, Plan 4b merged at `7f82f3f9` with its gates recorded,
the sidecar's steady-clock test, the CI fixes). P9-S1, P9-T02, every lane and P9-T16 start from it
or from the integration branch made from it.

**Spec:** `docs/specs/2027-01-04-release-1-0.md` (decided under the owner's delegation and revised
after three design reviews, with its [Research](../specs/2027-01-04-release-1-0.md#research) giving
each bug's cause, [Decisions](../specs/2027-01-04-release-1-0.md#decisions),
[Limits](../specs/2027-01-04-release-1-0.md#limits) and
[Budgets](../specs/2027-01-04-release-1-0.md#budgets)). Plan 4b's spec
`docs/specs/2026-12-31-viewers-follow-up.md` holds for its part; its release task P4-T37 is
superseded by P9-T16.

**The release rule (the owner's, binding).** P9-T16 tags v1.0.0 on a remote branch `release/1.0.0`
and runs the release workflow there, so installers are built for the owner's manual test. The
remote main, the tap, the bucket and the README's download links stay on 0.12.0 until the owner
merges; P9-T16 does not push main or update them.

## Global Constraints

The Global Constraints of Plans 1 to 8b hold unchanged, plus:

- **Initial JS: one cap, 173,610 B** (the first chunk on `main` at `26bf67d5`, by the gate's
  measure; P9-S1 M1): Plan 9 ends at or under it. P9-T02 makes the room (the window module out,
  3,204 B by the gate's measure) and P9-S1 M1 measured a scratch build with P9-T02's stubs and wires
  in place at 170,883 B, 2,727 B under the cap; the lanes spend
  at most their allowance on top of P9-T02's own measure: A 1,000 B, B 450 B (both raised from
  900 B and 150 B by the controller, out of the unallocated room), C 50 B, D 250 B
  (`paneColumns`, the store's weights, the tree press loader), E 250 B, F 100 B. A lane that needs
  more reports it; the orchestrator moves the next candidate (the Markdown syntax extensions) on the
  integration branch.
- Lazy chunks and budgets as the spec's Budgets table gives them; P9-T02 adds or raises every
  budget file there (including `webview` 4 KiB and `editorLibrary` 119 KiB); P9-S1 M2 found no
  shared chunk (`ContextMenu` joins `openWith`), so a shared chunk its own build shows is reported.
  A lane whose change makes another new chunk reports it.
- The page's script policy and nonces do not change; only the style rule stops being modified
  (spec Decision 4).
- Files from outside, "Open with…" and tree attaches go through the viewer's grants and the known
  folders: a path from outside is granted only after the log holds and claims it; "Open with…" takes
  a viewer id and refuses folders, programs and aliases, and its picker runs in the core; a tree
  attach admits only canonical paths inside a known folder.
- Peroun never becomes a type's default app: no stock file associations on Windows or Linux.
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
   `plugin_commands_match_by_their_own_name`); the toolbar row and its menus (P9-T04
   `toolbar_is_one_row_at_every_width`, `open_menus_are_never_clipped`, and the browser checks); the
   include field (P9-T08 `include_field_is_one_line_and_empty`); the served page policy (P9-T13
   `page_policy_keeps_inline_styles`); a file's own repository (P9-T09
   `nested_repository_files_use_their_own_repository`); the controls (P9-T08
   `controls_have_the_app_rules`, and the release round's headless check).
2. A path from outside is granted only once the system or a launch named it, and only once (P9-T13
   `unrecorded_paths_are_refused`, `a_path_is_claimed_once`, `outside_log_is_capped`,
   `unclaimed_taken_paths_count_toward_the_cap`); folders never open and are reported
   (`a_folder_argument_gives_the_notice`); a cold launch's open event is kept
   (`log_exists_before_setup`).
3. "Open with…" opens only a file the viewer granted, by viewer id, never a program or an alias,
   never through a shell, and a cancel does nothing (P9-T14 `open_with_goes_by_viewer_id`,
   `open_with_refuses_programs_and_aliases`, `mac_open_args_are_separate_and_absolute`,
   `cancelled_pick_opens_nothing`; Windows `open_with_dialog_gets_the_parent_and_plain_path`).
4. A pending option is the owner's last pick and nothing else, and it reaches the agent before any
   message sent after it: one per kind, `bypassPermissions` refused before it is kept, no level sent
   unasked, a message held behind pending options and never sent when the pending mode fails or
   does not answer (P9-T03 `the_last_pick_wins`, `bypass_is_refused_before_queueing`,
   `nothing_is_sent_unasked`, `a_prompt_while_waiting_follows_the_pending_options`,
   `waiting_ends_when_supported_models_fails`, `a_failed_pending_mode_holds_back_the_message`,
   `a_pending_option_that_never_answers_times_out`).
5. A tree attach admits only paths inside a known folder, never a link out (P9-T11
   `tree_attach_refuses_paths_outside_the_folder`, `tree_attach_refuses_links_out`,
   `tree_attach_takes_a_folder`; P9-T16 `tree_drop_attaches_end_to_end`).
6. Peroun takes no type's default (P9-T13 `mac_types_are_viewer_alternate`,
   `windows_hooks_never_write_a_default`, `windows_config_has_no_file_associations`,
   `linux_desktop_file_has_no_mime_types`; the release workflow's Windows build step that fails on
   `APP_ASSOCIATE` or a default value in the generated installer script, run by the dry run).
7. The script policy is unchanged (P9-T13 `script_policy_is_unchanged`).
8. Tool details are folded for every tool name, permission cards excepted (P9-T05
   `every_tool_starts_folded`, `permission_cards_keep_their_diff`).
9. Notifications follow the rule over focus, visibility and the setting, and carry no chat text
   (P9-T15 `notify_rule_by_focus_visibility_and_setting`, `notices_carry_the_state_only`).
10. Drags do only what their label says (P9-T11 `drop_labels_match_the_action`,
    `shift_inserts_a_mention`, `folders_do_not_open_in_a_pane`).
11. Divider and keyboard sizing keep panes at their minimum and fit any row, and are saved (P9-T10
    `panes_keep_their_minimum`, `minimum_shrinks_when_the_row_is_too_narrow`, `divider_keys`,
    `sizes_round_trip_through_the_layout`).
12. Every new limit is a named constant tested at N and N + 1 (P9-T02
    `release_limits_match_the_spec`, and each task's cap tests).
13. Nothing new loads at start and initial JS ends within the cap (P9-T02
    `window_calls_leave_the_first_chunk`, `new_slots_are_lazy`; P9-T16's fresh-load check and bundle
    table).
14. Plan 4b's own Review Focus holds in the release round (its plan's list, checked again by
    P9-T16).
15. The release follows the owner's rule: nothing reaches remote `main`, the tap, the bucket or the
    README's download links, and the release is never the latest while its tag is off `main`
    (P9-T16's steps, `release_workflow_marks_off_main_tags_prerelease`).

## Owner decisions

The owner decided on 2026-12-28: 1.0.0 next, unsigned; one combined plan with Plan 4b and one
test round; Plans 5b and 6b after 1.0.0; build and release without stopping; the README and its
screenshots checked; the release rule above. Every other call is the coordinator's under that
delegation, recorded in the spec's [Decisions](../specs/2027-01-04-release-1-0.md#decisions); its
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
| B — tool rows and tasks | P9-T05 → P9-T06 | `app/ui/src/chat/{ToolCard,ToolGroup,TasksSlot,TasksStrip}.tsx`, `chat/tool-card.css`, `chat/tasks/**`, `sidecar/src/claude/{tasks,map}.ts` (`map.ts` for the tool names by id, P9-S1 E3); tests: new `app/ui/tests/{p9-tools,p9-tasks}/**`, `sidecar/tests/task-kinds.test.ts`; deletes `app/ui/tests/interfaces-9/lane-b.test.ts` |
| C — editor, search, controls and a file's repository | P9-T07 → P9-T08 → P9-T09 | `app/ui/src/editor/**`, `app/ui/src/search/**`, `app/ui/src/ui/controls.css`, `app/ui/src/TranscriptView.tsx`, `app/ui/src/viewer/code/{CodeView.tsx,changes/**}`, `app/src-tauri/src/viewer/{read,hunks}.rs`; tests: new `app/ui/tests/{p9-find,p9-controls,p9-new-files}/**`, `app/src-tauri/tests/own_repository.rs`; deletes `app/ui/tests/interfaces-9/lane-c.test.ts` |
| D — panes, tree drag and nested repositories | P9-T10 → P9-T11 → P9-T12 | `app/ui/src/workspace/{store.ts,panes.css}`, `app/ui/src/workspace/panes/**`, `app/ui/src/workspace/treeDrag/**`, `app/ui/src/chat/treeDrop.ts`, `app/ui/src/explorer/**`, `app/src-tauri/src/editor/tree.rs`, `app/src-tauri/src/attachments/tree.rs`; tests: new `app/ui/tests/{p9-panes,p9-tree-drag,p9-nested}/**`, `app/src-tauri/tests/{tree_repositories,tree_attach}.rs`; deletes `app/ui/tests/interfaces-9/lane-d.test.ts` and `app/src-tauri/tests/stubs_9_d.rs` |
| E — the page policy, files from outside and Open with | P9-T13 → P9-T14 | `app/src-tauri/tauri.conf.json` (its `security` key), `app/src-tauri/tauri.{macos,windows,linux}.conf.json`, `app/src-tauri/windows/**` (the installer hook and the WiX fragment), `app/src-tauri/linux/**` (the desktop template), `app/src-tauri/src/{outside,open_with}.rs`, `crates/peroun-winproc/src/open_with.rs`, `app/ui/src/workspace/outside.ts`, `app/ui/src/ui/openWith.ts`, `app/ui/src/chat/FileLink.tsx`, `app/ui/src/viewer/header/**`; tests: new `app/src-tauri/tests/{page_policy,outside_files,declared_types,open_with}.rs`, `crates/peroun-winproc/tests/open_with.rs`, `app/ui/tests/{p9-outside,p9-open-with}/**`; deletes `app/src-tauri/tests/stubs_9_e.rs` and `app/ui/tests/interfaces-9/lane-e.test.ts` |
| F — notifications | P9-T15 | `app/ui/src/notify.ts`, `app/ui/src/workspace/{attention.ts,SettingsView.tsx}`, `app/ui/src/workspace/toast/**` but `signal.ts`; tests: new `app/ui/tests/p9-notify/**`; deletes `app/ui/tests/interfaces-9/lane-f.test.ts` |
| — (after the lanes) | P9-T16 | `.github/workflows/release.yml`, `xtask/tests/release_workflow.rs`, `app/src-tauri/tests/release_end_to_end.rs`, `app/ui/tests/p9-release/**`, `app/ui/src/demo/**`, `app/ui/tests/demo/**`, `docs/verification/{plan-4b,plan-9}.md`, `docs/tasks/P2-T16-manual-checks-on-a-real-desktop.md`, `CONTEXT.md`, `docs/architecture.md`, `README.md` (not its download links), `docs/images/**`, `CHANGELOG.md`, `changelog.d/**`, version files, `docs/tasks/**` front matter |

Each feature task also adds its own `changelog.d/<name>.<kind>.md`; the names differ.

P9-T02 creates one stub test file per lane that fills stubs
(`app/ui/tests/interfaces-9/lane-{a..f}.test.ts`, `app/src-tauri/tests/stubs_9_{d,e}.rs`). Each
belongs to its lane: the lane's first test author deletes it in the `test(<id>)` commit, before any
stub is filled.

Order: P9-S1 starts on `main` at `26bf67d5` (the design branch merged it); P9-T02 after P9-S1 on an
integration branch `lane/p9-int` made from `main`. Then lanes A to F start at once from it. Each
lane merges into `lane/p9-int` after its own final `cargo xtask check` on a rebase onto it. P9-T16
starts after all lanes have merged and releases from `lane/p9-int` pushed as `release/1.0.0`; local
and remote `main` stay as they are until the owner merges.

Frozen after P9-T02: `app/src-tauri/src/{lib,state}.rs`, `app/src-tauri/src/attachments/mod.rs`,
`app/src-tauri/src/editor/mod.rs`, `app/src-tauri/src/viewer/mod.rs`,
`app/src-tauri/capabilities/**`, `app/ui/src/{api,agent-types,releaseLimits,theme}.ts`,
`app/ui/src/main.tsx`, `app/ui/src/App.css`, `app/ui/src/ui/windowCalls.ts`,
`app/ui/src/workspace/toast/signal.ts`, `app/ui/src/workspace/Workspace.tsx`,
`app/ui/src/viewer/openFile.ts`, `app/ui/src/viewer/ViewerView.tsx`,
`app/ui/src/workspace/Pane.tsx`, `sidecar/src/{protocol,server,backend}.ts`,
`sidecar/src/claude/limits.ts`, `fixtures/release-1-0/**`, `xtask/src/check.rs`, every
`Cargo.toml`, `Cargo.lock`, every `package.json`, `package-lock.json`, `deny.toml`, `typos.toml`,
`THIRD_PARTY_NOTICES.md` and every lazy-chunk budget file. A lane that needs a change there reports
it, and the orchestrator makes it on `lane/p9-int` and rebases the lanes.

Cross-lane facts that hold without shared files:

- The served page policy is tested in a gate run of its own (P9-S1 E4): P9-T02 adds to
  `xtask/src/check.rs` the run `cargo nextest run -p peroun --features tauri/custom-protocol -E
  'binary(page_policy)' --no-tests=pass` with `TAURI_CONFIG` naming only `app/ui/index.html` as
  `frontendDist`, outside the coverage runs; it starts only once lane E writes
  `app/src-tauri/tests/page_policy.rs` by that exact name (until then the gate prints "page
  policy: no test yet"; spec, Amendments from P9-T02, 2), and that test writes the served header
  to `target/served-policy.txt` for P9-T16's headless server.

- Every new IPC command exists from P9-T02, registered in `lib.rs`, and answers `NOT_AVAILABLE`
  until its lane replaces the stub (`attachment_add_tree_paths` lane D; `outside_files_take`,
  `viewer_open_outside`, `open_with_pick` lane E); the UI lanes test against mocks of `api.ts`.
- P9-T02 wires every call another lane's stub answers, so no lane edits a caller:
  - `Composer.tsx` calls `useTreeDrop(area, { sessionKey, cwd, onAttach, onInsert })`, with
    `onAttach(paths)` calling `attachmentAddTreePaths` through the composer's attach path (so the
    chips show) and `onInsert(text)` inserting at the caret (lane A keeps the call; lane D fills
    `chat/treeDrop.ts` and the command);
  - `Workspace.tsx` lays the panes with `paneColumns(sizes)`, renders the lazy `PaneDividers` with
    two panes or more, dispatches the store's `resizePanes` (lane D); starts the lazy `outside`
    module when idle with `show(file)` opening a `ViewerFile` in the focused pane and
    `notice(text)` (lane E); listens through `onNoticeAsked` and renders the lazy `NoticeSlot`
    with the asks and `onShow(sessionKey)` focusing the session's tab (lane F); passes the session
    key to `notifyAttention`; honours `OpenFileOptions.pane`;
  - `explorer/ExplorerPanel.tsx`'s menu appends
    `openWithChoices(() => viewerOpen(path).then((f) => f.id))` after "Open in default app", a
    fresh id that `ui/openWith.ts` closes after the pick (lane D keeps the call; lane E fills
    `ui/openWith.ts`; spec, Amendments from P9-T02, 1);
  - `ViewerView.tsx` passes the viewer's file to `viewer/header/Header.tsx`, which lane E owns;
  - `theme.ts` and `notify.ts` call `ui/windowCalls.ts` (real in P9-T02);
  - `lib.rs` manages an `OutsideLog` on the builder before `setup`; records the first launch's
    arguments (`args_os`, the program left out) in `setup`, a second launch's arguments and folder
    in the single-instance callback, and `RunEvent::Opened` URLs on macOS, through
    `outside::paths_from_args`, `paths_from_urls` and `OutsideLog::record` (stubs until lane E);
    then emits `outside-files` once the window exists;
  - the sidecar's `server.ts` answers `session/setMode`, `setModel` and `setEffort` with what the
    backend's method returns (`{ queued: false }` until lane A).
- P9-T02 moves CSS out of `App.css` byte for byte, in order, so each lane owns its rules: the
  composer toolbar, pills, send and stop rules into `chat/composer-extras.css` (lane A), the tool
  card rules into `chat/tool-card.css` (lane B), the `.panes` and `.pane` rules into
  `workspace/panes.css` (lane D); the computed styles of the `chat` and `empty` scenes are equal
  before and after.
- P9-T02 makes real and tested: `ui/windowCalls.ts`; `workspace/toast/signal.ts`; `FolderEntry.repo`
  (always `false` until lane D); `Pane.size` and `Layout` sizes with equal weights (lane D adds
  split, close and clamp rules); `TaskInfo`'s new fields with their defaults in `tasks.ts`'s blank
  task (lane B maps them); the `optionsQueued` and `promptsReturned` event types (lane A handles
  them); `releaseLimits.ts`, `sidecar/src/claude/limits.ts` and the Rust constants.
- `fixtures/release-1-0/**` (P9-S1: the agent's command list for a synthetic plugin, task frames of
  every type, the start timings) is read-only for every lane; a fixture a lane needs and lacks is
  reported, and the orchestrator adds it.

## Shared files

- `app/ui/src/chat/Composer.tsx` is lane A's; lane D's tree drop reaches it only through the
  `useTreeDrop` call P9-T02 wires.
- `app/ui/src/explorer/ContextMenu.tsx` (lane D's) is read and called by lane E for the chat link
  menu, never edited by it; the shared chunk it makes has the budget P9-T02 sets.
- `app/src-tauri/tauri.conf.json`: lane E owns it; no other lane edits it.
- Release files: `CHANGELOG.md`, `changelog.d/**`, version files, `README.md`, `docs/images/**`,
  `CONTEXT.md`, `docs/architecture.md`, `docs/tasks/README.md` (the progress table `cargo xtask
  tasks` writes), `docs/tasks/P2-T16-manual-checks-on-a-real-desktop.md`, `app/ui/src/demo/**` and
  `app/ui/tests/demo/**` (new scene ids only, prefixed `p9-`): P9-T16 only.

---

### P9-S1: Release 1.0 probe (lane 0, first)

Measurements first, on `main`: the first chunk and the `webview` chunk, then both again on a scratch
build with the window calls replaced and P9-T02's stubs and wires in place (M1); every chunk the
Budgets table names, and the shared chunks the planned imports make (M2). Then, with the installed
agent run only with a temporary home and config folder, a made-up key and the fake model service:
the agent's answers before the first turn with no hooks, a 6 s and a 40 s start hook, and a prompt
sent during the hook after a mode pick, and whether `setPermissionMode` settles while no prompt has
been pushed (E1); the command names for a synthetic plugin's command and
skill (E2); task frames for a background shell, a background and a foreground subagent, a workflow
and a monitor (E3). Then reads: the framework's served page policy, through a test (E4); the macOS
notification library's send path (E5); the open-file inputs and their order against `setup`, the
installer's association lines, the Linux desktop file (E6); the capabilities the window calls need
(E7); the window's drop handler and the webview's drag events (E8); real-desktop rows to P2-T16
(E9). Done: the spike document, the fixtures with their README, the rulings applied.

### P9-T02: Interfaces and room (lane 0, after P9-S1)

The window calls and the notice signal, the CSS moves, every new type, constant, command
registration, stub, slot, wire and budget; the stub test files. **Tests:**
`release_limits_match_the_spec` (three), `window_calls_invoke_the_window_commands`,
`window_calls_leave_the_first_chunk`, `notice_signal_reaches_its_listener`,
`new_commands_are_registered`, `new_wrappers_invoke_their_commands`, `new_slots_are_lazy`,
`folder_entries_carry_repo`, `layout_reads_sizes_or_equal_weights`, `open_file_takes_a_pane`,
`notify_gets_the_session_key`, `set_option_answers_pass_through`, `task_info_defaults`,
`outside_log_is_managed_before_setup`, `moved_css_keeps_its_order`, and the per-lane stub tests,
which their lanes delete.

### P9-T03: The agent's options before the first turn (lane A)

Pending options in the sidecar, a message held behind them, the late settings answer, pills at once
from the last known list, "Starting the agent…". **Tests:**
`options_asked_before_the_answer_apply_after_it`, `the_last_pick_wins`,
`bypass_is_refused_before_queueing`, `nothing_is_sent_unasked`,
`a_prompt_while_waiting_follows_the_pending_options`,
`a_prompt_without_pending_options_goes_at_once`, `waiting_ends_when_supported_models_fails`,
`a_failed_pending_option_is_a_notice`, `a_failed_pending_mode_holds_back_the_message`,
`a_pending_option_that_never_answers_times_out`, `stop_returns_held_messages`,
`after_the_answer_calls_go_straight_through`,
`a_late_settings_answer_counts`, `an_answer_past_the_late_limit_is_dropped`,
`a_pending_mode_wins_over_the_settings_mode`, `pills_show_before_the_agent_answers`,
`last_known_models_are_kept_per_agent_and_profile`, `model_cache_caps`,
`a_pick_before_the_answer_says_it_waits`, `starting_note_after_one_second`.

### P9-T04: The message box's row, slash commands and the context line (lane A)

**Tests:** `plugin_commands_match_by_their_own_name`, `prefix_ranks_before_parts_before_contains`,
`matching_ignores_case_and_keeps_the_agent_order`, `slash_rows_are_capped`,
`toolbar_is_one_row_at_every_width`, `open_menus_are_never_clipped`,
`narrow_boxes_hide_suffixes_not_names`, `context_label_shows_the_percentage`,
`context_tooltip_names_the_tokens`.

### P9-T05: Tool details folded (lane B)

**Tests:** `every_tool_starts_folded`, `file_changes_show_their_counts_folded`,
`opening_a_file_change_loads_its_diff`, `permission_cards_keep_their_diff`, `groups_stay_folded`.

### P9-T06: The background tasks bar (lane B)

**Tests:** `workflow_and_monitor_tasks_have_their_kind`, `ambient_tasks_do_not_count`,
`unknown_types_keep_their_word`, `bar_shows_running_chips_newest_first`, `chips_are_capped`,
`a_chip_opens_the_panel_at_its_task`, `times_tick_from_the_reported_duration`,
`finished_count_and_clear`, `the_strip_shows_until_the_chunk_loads`.

### P9-T07: The editor's find bar (lane C)

**Tests:** `find_bar_is_peroun_s_own`, `mod_f_focuses_the_find_field_with_the_selection`,
`find_bar_keys_match_the_library`, `toggles_set_the_query`, `match_count_reads_n_of_m`,
`replace_row_only_in_edit_mode`, `find_bar_controls_are_named`,
`find_bar_uses_tokens_in_both_themes`.

### P9-T08: The search field, controls and the transcript buttons (lane C)

**Tests:** `include_field_is_one_line_and_empty`, `include_placeholder_is_an_example`,
`controls_have_the_app_rules`, `aria_disabled_looks_disabled`,
`transcript_buttons_use_the_app_style`.

### P9-T09: A file's own repository and new files (lane C)

**Tests:** `nested_repository_files_use_their_own_repository`,
`files_without_a_nested_repository_keep_the_root`, `own_repository_stays_inside_the_root`,
`new_files_show_as_themselves`, `tracked_files_without_changes_keep_the_line`,
`reject_uses_the_file_s_repository`.

### P9-T10: Resizable panes (lane D)

**Tests:** `dividers_between_panes`, `one_pane_loads_no_dividers`, `dragging_moves_the_line`,
`panes_keep_their_minimum`, `minimum_shrinks_when_the_row_is_too_narrow`, `divider_keys`,
`double_click_and_enter_make_equal`, `split_halves_the_source_pane`,
`close_gives_the_weight_to_the_neighbour`, `sizes_round_trip_through_the_layout`,
`weights_are_clamped_on_load_and_resize`, `divider_is_a_named_separator`.

### P9-T11: Drag from the file tree (lane D)

**Tests:** `tree_attach_refuses_paths_outside_the_folder`, `tree_attach_refuses_links_out`,
`tree_attach_takes_a_folder`, `tree_attach_is_capped`, `a_press_that_moves_starts_a_drag`,
`a_click_still_opens`, `drop_labels_match_the_action`, `dropping_on_a_message_box_attaches`,
`shift_inserts_a_mention`, `paths_outside_the_session_insert_whole`,
`dropping_on_a_pane_opens_there`, `folders_do_not_open_in_a_pane`,
`frames_take_no_pointer_events_while_dragging`, `escape_cancels`,
`the_drag_chunk_loads_on_press`.

### P9-T12: Nested repositories in the tree (lane D)

**Tests:** `folders_holding_git_are_marked_repo`, `nested_repositories_take_no_outer_marks`,
`expanding_a_nested_repository_asks_its_status`, `nested_status_is_capped`,
`a_capped_repository_says_so`.

### P9-T13: The page policy, declared types and files from outside (lane E)

**Tests:** `page_policy_keeps_inline_styles`, `script_policy_is_unchanged`,
`mac_types_are_viewer_alternate`, `windows_hooks_never_write_a_default`,
`linux_desktop_file_has_no_mime_types`, `args_keep_existing_files_only`,
`relative_args_use_the_launch_folder`, `non_utf8_args_are_kept_or_skipped_whole`,
`urls_keep_file_urls_only`, `outside_log_is_capped`, `unclaimed_taken_paths_count_toward_the_cap`,
`a_claimed_path_frees_its_place`, `unrecorded_paths_are_refused`, `a_path_is_claimed_once`,
`outside_files_are_their_own_root`, `a_folder_argument_gives_the_notice`,
`batches_open_twenty_and_name_the_rest`, `take_drains_the_log`, `log_exists_before_setup`,
`windows_config_has_no_file_associations`; on the hosted Windows runner
`windows_args_with_drive_and_unc_paths`.

### P9-T14: Open with (lane E)

**Tests:** `open_with_goes_by_viewer_id`, `open_with_refuses_programs_and_aliases` (also on the
hosted Windows runner), `windows_program_extensions`, `open_with_refuses_folders`,
`mac_open_args_are_separate_and_absolute`, `open_with_closes_its_viewer_id`,
`cancelled_pick_opens_nothing`, `linux_answers_unsupported`, `link_menu_offers_the_choices`,
`link_menu_keys`, `tree_and_header_offer_open_with`, `header_open_with_keeps_the_tab_id`,
`open_with_hidden_where_unsupported`; on the hosted Windows
runner `open_with_dialog_gets_the_parent_and_plain_path`.

### P9-T15: Notifications (lane F)

**Tests:** `notify_rule_by_focus_visibility_and_setting`, `in_front_setting_is_off_by_default`,
`in_front_raises_a_notice_too`, `notices_carry_the_state_only`, `notices_are_capped_and_expire`,
`show_focuses_the_session`, `test_waits_with_a_countdown`, `test_cancel_sends_nothing`,
`test_sends_at_once_with_the_in_front_setting`, `macos_result_line_explains_the_list`.

### P9-T16: Verification and 1.0.0 (after the lanes)

- [ ] Gates on `lane/p9-int`; Plan 4b's cross-lane tests and Plan 9's
  (`outside_file_opens_end_to_end`, `nested_repository_diff_end_to_end`,
  `tree_drop_attaches_end_to_end` through the real command, and on the hosted Windows runner
  `windows_outside_args_end_to_end`); bundle and binary tables against 0.12.0.
- [ ] Plan 4b's demo scenes and Plan 9's (`p9-*`); headless checks at three sizes in both themes,
  served with the framework's served policy; no bare control; no new chunk at start (in a scene
  without tasks); no request outside the app; findings fixed in one wave.
- [ ] README checked against the app (its download links left on 0.12.0), its stale screenshots
  taken again from the demo, headless.
- [ ] `docs/verification/plan-4b.md` updated for its release in 1.0.0,
  `docs/verification/plan-9.md` with the owner's steps after the merge; P2-T16 lists for both
  plans; `CONTEXT.md`, architecture.
- [ ] Changelog `[1.0.0]`; version 1.0.0; push `release/1.0.0`, the dry run, tag v1.0.0 on it,
  the release workflow (changed first: off-main tags publish as a pre-release, the Windows build
  checks its installer script; P9-T16's two workflow tests), watched with `curl` through the REST
  API, never `gh`; remote `main`, the tap, the bucket and
  the README's download links left on 0.12.0. P4-T37 and its umbrella P4-T20 done with Plan 9's
  tasks.

## Deferred

`P9-T17` (planned): the spec's Not in this plan (the macOS banner while Peroun is in front, "Open
with…" on Linux, declared types on Linux, folders from outside, a tasks count for all sessions) and
its What is left. Plans 5b (`P5-T20`) and 6b (`P6-T14`) follow 1.0.0; `P4-T38` and `P8-T27` keep
their rows.
