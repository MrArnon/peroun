# Agent Configuration Follow-up Implementation Plan (Plan 8b)

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development to
> implement this plan task by task, with the blind-test protocol. Each task's status and its full
> detail live in `docs/tasks/<id>-<slug>.md`; this plan carries the rules shared by all of them.

**Goal:** finish Plan 8's follow-up list: the items plugins bring, a skill's other files, imports
inside instruction files and keyboard settings shown in the configuration view; other agents'
documented files shown read-only and masked; one list of hidden characters; one rule for which
hooks can be test-run, test-runs on Windows and with a real session's last input; git's function
context in the previews' own hunk headers; no write to a level the view shows read-only; the
agent's key moved from a settings file into a connection profile's keychain entry; open sessions
told of changes made outside Peroun; backups of deleted files restorable. Release 0.15.0.

**Architecture:** `peroun-config` gains pure modules for plugin folders (`plugins`), imports
(`imports`), other agents' files and their masks (`others`) and file stamps (`stamps`), skill files
in its scanner, and one run rule in `hooks`. The host's `config/` folder gains one file per part:
the moved line diff with function context (`diff.rs`), the read-only rulings (`rulings.rs`), deleted
files (`deleted.rs`), session samples (`samples.rs`), plugin items through Plan 3's listing
(`plugin_items.rs`), the key move (`move_key.rs`), the outside-change poll (`watch.rs`) and other
agents (`others.rs`); the test-run runner learns Windows. The UI adds rows and expanders to the
Files and Hooks tabs, a lazy "Other agents" tab, a sample source in the test-run panel and a key
move in the Environment form. The sidecar does not change.

**Tech stack:** as before; no new dependency anywhere.

**Spec:** `docs/specs/2027-01-03-agent-configuration-follow-up.md` (decided under the owner's
delegation, with its [Decisions](../specs/2027-01-03-agent-configuration-follow-up.md#decisions),
[Research](../specs/2027-01-03-agent-configuration-follow-up.md#research) and
[Limits](../specs/2027-01-03-agent-configuration-follow-up.md#limits)); parent spec
`docs/specs/2026-12-30-agent-configuration.md`, whose rules hold unless the follow-up's spec changes
them.

## Global Constraints

Plan 8's Global Constraints hold unchanged, plus:

- Initial JS: the plan adds 0 B; the cap is the first chunk of 0.14.0 (P8-S2's M1, by the gate's
  measure) plus 128 B, under the gate (174,080 B). The new view is the lazy chunk `OtherAgentsTab`
  (4 KiB), with its budget file added by P8-T14; every other change lands in Plan 8's lazy chunks
  within their budgets.
- Nothing is written outside Plan 8's roots; other agents' files, plugin folders and imports
  outside the roots are read-only on every path: their ids live in namespaces of their own
  (`oth-`, `plg-`, `imp-`) apart from Plan 8's `ConfigIds` (`cfg-`, never a plugin file or an
  unrouted import), and every
  id-based write path resolves through `ConfigIds` alone, so it answers an unknown item for
  theirs.
- The key a move takes is read by the core from the file, handed to the keychain through
  `KeyStore`, read back, and only then removed from the file; it never reaches the webview, a log,
  a `Debug` output, an argument list or the sidecar's pipe.
- A level the overview rules read-only is refused by every write path (`rulings::refusal`), editor
  saves of any origin included.
- Test-runs keep Plan 8's rules on every system: the native confirmation every time (now naming
  the shell), the scratch folder, the cleaned environment, the limits, the whole tree ended.
- No test reads the owner's home, config directory, keychain or another agent's files: Plan 8's
  guard and test home cover every new test path and the other agents' variables (`CODEX_HOME`,
  `COPILOT_HOME`, `VIBE_HOME`, `OPENCODE_CONFIG`, `GEMINI_CLI_HOME`,
  `GEMINI_CLI_SYSTEM_SETTINGS_PATH`, `GEMINI_CLI_SYSTEM_DEFAULTS_PATH`, `QWEN_HOME`,
  `QWEN_CODE_SYSTEM_SETTINGS_PATH`, `QWEN_CODE_SYSTEM_DEFAULTS_PATH`, `KIMI_CODE_HOME`; P8-S2's
  E8). Only P8-S2
  runs the real agent, with a temporary home and config directory and the fake model service; it
  never runs another agent's program.
- Windows-only tests are `#[cfg(windows)]`, built by `cargo xtask windows-check` on the Mac and run
  on the hosted Windows runner; their results go in the verification record.
- No lane edits a file the "Frozen after P8-T14" list below names, nor a file another lane owns.
- Each feature task adds the changelog fragment its task file names.
- Commits: `test(<id>): …`, then `feat(<id>): …`; signed off (`-s`) with the `Co-Authored-By`
  trailer the orchestrator's instructions name; identity MrArnon `<max.polyakov.vrn@gmail.com>`
  only. Never `git stash`, never amend, never `--no-verify` (test authors in sparse trees excepted),
  always explicit pathspecs. Full SHAs in task front matter.
- Comments say why, briefly; no task ids in code, comments or test names.
- Hosted runners are slow: every timing assertion allows at least five times the measured time, and
  none is under 2 s, except the limits under test, which are checked with injected clocks.
- The owner's window rule holds for every check: no app window, no visible browser, no `open -a`,
  no built app binary run; browser checks headless; anything needing a real window is a P2-T16 row.

## Review Focus

1. Nothing is written to another agent's file, a plugin folder or an import outside the roots: no
   write path accepts their ids (P8-T14 `config_ids_never_name_plugin_files_or_unrouted_imports`;
   P8-T23
   `other_ids_are_never_written`; P8-T19 `plugin_items_open_read_only`,
   `plugin_hook_ids_do_not_run`, `plugin_item_ids_are_never_written`; P8-T20
   `outside_imports_do_not_open`, `unrouted_import_ids_are_never_written`; P8-T21
   `only_config_ids_move`); an import outside the agent's folders and the known folder is never
   read, a link pointing out included (P8-T20 `outside_imports_are_not_read`,
   `import_reads_are_budgeted`).
2. A moved key is never lost and never shown: keychain first and read back, then the file; a
   failure on either side loses nothing; the value appears in no preview, answer, log or `Debug`
   (P8-T21 `keychain_first_then_the_file`, `keychain_failure_writes_nothing`,
   `keychain_failure_leaves_no_profile`, `cancelled_or_invalid_saves_touch_no_keychain`,
   `file_failure_keeps_both`, `the_value_never_leaves_the_core`; P8-T14
   `move_key_hooks_wrap_the_write`,
   `key_store_round_trips_through_profiles`, the read-back through the store that wrote); the key
   leaves the file's backups too (P8-T21 `moved_key_leaves_no_backup_in_clear`; P8-T26
   `moved_key_reaches_the_profile_then_leaves_the_file`).
3. A ruled level is refused on every path, forms, switches, new files, deletes, restores, key moves
   and editor saves of any origin (P8-T16 `ruled_user_level_refuses_every_path`,
   `same_file_project_level_is_refused`, `same_file_leaves_the_user_level_writable`,
   `user_ruling_clears_from_any_overview`, `a_ruling_clears_with_the_next_overview`,
   `ensure_asks_once_before_any_overview`,
   `ruled_files_open_read_only_in_the_editor`; P8-T14 `editor_open_takes_the_refused_line`; P8-T26
   `ruled_level_refuses_forms_hooks_and_editor`).
4. One run rule decides the overview's "Test run" and the run, for every `shell` value (P8-T15
   `run_shell_by_member`, `overview_and_run_share_the_rule`).
5. A Windows test-run is as contained as a Unix one: the confirmation naming the shell, the scratch
   folder, the cleaned environment with names in any case, the limit, the whole tree ended (P8-T17
   `windows_runs_end_their_tree`, `windows_runs_clean_the_environment_in_any_case`,
   `windows_runs_stop_at_the_limit`, `run_answers_name_the_shell`; P8-T14
   `run_text_names_the_shell`, `run_confirmation_gets_the_full_path`).
6. A session sample never passes a real transcript or folder: `cwd` and `transcript_path` stay in
   the scratch folder, the sample is capped and checked again at the run (P8-T18
   `samples_keep_scratch_paths`, `session_samples_are_capped`); it is deliberately not masked
   (the spec's Decision 34) and never logged (`session_samples_keep_the_history_values`).
7. Secrets stay masked in every new place: other agents' texts in every notation, plugin hook
   commands, imports' specs (P8-T23 `masked_json_values`, `masked_toml_and_env_lines`,
   `other_text_is_masked_and_capped`; P8-T19 `plugin_hooks_are_masked_and_not_runnable`; P8-T20
   `import_specs_are_masked`); sign-in files are never listed (P8-T23
   `secret_only_files_are_never_listed`); `installPath` never reaches the webview (P8-T14
   `plugin_list_carries_install_path`).
8. Outside notices are true and quiet: baselines silent, one notice after a change settles,
   Peroun's own writes never announced, apply-now categories and memory left out, one line per
   session per poll (P8-T22 `baselines_announce_nothing`, `a_settled_change_is_announced_once`,
   `own_writes_are_not_announced`, `plugin_manager_writes_are_not_outside`,
   `apply_now_categories_are_dropped`, `memory_is_not_watched`;
   P8-T26 `outside_change_reaches_the_right_session_once`, `own_save_is_announced_once_only`); the
   poll is bounded, walks as the scan does, walks the user level once and stops its walk at
   `MAX_WATCHED_FILES` (P8-S2's M3; P8-T14 `walk_paths_is_the_stamps_walk`,
   `walk_paths_stops_at_the_limit`; P8-T22 `watched_files_are_capped`, `the_walk_stops_at_the_cap`,
   `watched_folders_are_capped`, `the_user_level_is_walked_once`).
9. Hidden characters come from one list: tag characters stripped, refused and shown as codes by
   every caller, the confirmations' output unchanged (P8-T15 `tag_characters_are_invisible_format`,
   `confirmations_show_tags_as_codes_unchanged`).
10. The previews' hunk headers equal git's for the fixture pairs (P8-T15 `hunk_headers_match_git`).
11. Plugin items come only from loaded plugins inside `<config>/plugins/` and never shadow a level's
    item (P8-T19 `loaded_plugins_by_scope_enabled_and_folder`,
    `install_paths_outside_plugins_are_counted`).
12. Skill files and `keybindings.json` save through the write rule with a backup; ordinary files
    save as before (P8-T20 `skill_files_route_and_save_with_a_backup`,
    `keybindings_are_listed_checked_and_backed_up`, `ordinary_files_still_save_as_before`).
13. Deleted files restore through the write rule with its checks and confirmations (P8-T16
    `restore_deleted_creates_through_the_write_rule`, `restore_deleted_asks_for_code`,
    `restore_deleted_refuses_bypass`).
14. Every new limit is a named constant tested at N and N + 1 (P8-T14
    `config_limits_match_the_spec`, `ui_limits_match_the_core`, and each task's cap tests).
15. No test touches the owner's configuration or another agent's files (P8-T14
    `config_tests_use_their_own_env`, `tests_run_with_their_own_home`, both extended).
16. Nothing new loads at start; initial JS ends within the plan cap (P8-T14
    `initial_code_calls_no_new_config_wrapper`, `other_agents_tab_slot_is_lazy`; P8-T24
    `other_agents_tab_is_lazy`; P8-T26's fresh-load check and bundle table).

## Owner decisions

The owner asked to finish everything planned and delegated every call on 2026-12-27. The spec's
[Decisions](../specs/2027-01-03-agent-configuration-follow-up.md#decisions) record each as decision
— why — cost if wrong; its [Not in this
plan](../specs/2027-01-03-agent-configuration-follow-up.md#not-in-this-plan) names the two parts
moved out to `P8-T27` with the condition that brings each back. P8-S2's rulings amend the spec, this
plan and the task files before the lanes start.

## Lanes

The lanes run in parallel worktrees after P8-T14, except lane B, which branches from lane A's
reviewed P8-T15 commit (its runner uses the one run rule). No two lanes edit the same file; tasks
within a lane run in the order listed, and `depends_on` records that order.

| Lane | Tasks, in order | Files the lane owns |
| --- | --- | --- |
| 0 — probe and interfaces | P8-S2 → P8-T14 | `docs/spikes/s11-config-follow-up-probe.md`, `fixtures/config/{diff,plugins,imports,history,others}/**`, `spike/p8b/**` (ignored); then the files P8-T14 lists |
| A — shared rules | P8-T15 → P8-T16 | `crates/peroun-cli/src/text.rs`, the run rule in `crates/peroun-config/src/hooks.rs`, `hidden` in `app/src-tauri/src/config/confirm.rs`, `shown` in `app/src-tauri/src/config/consent.rs`, `app/src-tauri/src/config/{diff,rulings,deleted}.rs`; tests: new `crates/peroun-cli/tests/tag_characters.rs`, `crates/peroun-config/tests/run_rule.rs`, `app/src-tauri/tests/{config_shared_rules,config_rulings,config_deleted}.rs`, and Plan 8's `crates/peroun-config/tests/code_identity.rs` and `app/src-tauri/tests/config_final_host.rs` for the run rule's `shell` cases only; deletes `crates/peroun-config/tests/smoke_8b_a.rs` and `app/src-tauri/tests/config_stubs_8b_a.rs` |
| B — test-runs (after P8-T15) | P8-T17 → P8-T18 | `app/src-tauri/src/config/{run,samples}.rs`; tests: new `app/src-tauri/tests/{config_run_shells,config_samples}.rs`, extends `app/src-tauri/tests/config_run_windows.rs` (on `main` since 0.11.0's last fix; its three tests stay) and owns the `TEXT_NO_WINDOWS_RUN` test of `config_run.rs`, which it deletes; deletes `app/src-tauri/tests/config_stubs_8b_b.rs` |
| C — what the agent loads | P8-T19 → P8-T20 | `crates/peroun-config/src/{plugins,imports}.rs`, `crates/peroun-config/src/scan.rs` but `walk_paths`, `app/src-tauri/src/config/{plugin_items,overview,write,files}.rs`; tests: new `crates/peroun-config/tests/{plugins,imports,skill_files}.rs`, `app/src-tauri/tests/{config_plugin_items,config_skill_files,config_imports}.rs`; deletes `crates/peroun-config/tests/smoke_8b_c.rs` and `app/src-tauri/tests/config_stubs_8b_c.rs` |
| D — keys and outside changes | P8-T21 → P8-T22 | `app/src-tauri/src/config/{move_key,watch}.rs`, `crates/peroun-config/src/stamps.rs`; tests: new `app/src-tauri/tests/{config_move_key,config_watch}.rs`, `crates/peroun-config/tests/stamps.rs`; deletes `crates/peroun-config/tests/smoke_8b_d.rs` and `app/src-tauri/tests/config_stubs_8b_d.rs` |
| E — other agents | P8-T23 | `crates/peroun-config/src/others.rs` but `system_root`, `app/src-tauri/src/config/others.rs`; tests: new `crates/peroun-config/tests/others.rs`, `app/src-tauri/tests/config_others.rs`; deletes `crates/peroun-config/tests/smoke_8b_e.rs` and `app/src-tauri/tests/config_stubs_8b_e.rs` |
| F — the view | P8-T24 → P8-T25 | `app/ui/src/config/ConfigView.tsx`, `app/ui/src/config/OtherAgentsTab.tsx`, `app/ui/src/config/{view,others}/**`, `app/ui/src/config/hooks/TestRun.tsx`, `app/ui/src/config/forms/{EnvForm,review}.tsx`, `app/ui/src/config/{config,hooks}.css`; tests: new `app/ui/tests/{config-rows,config-others,config-samples}/**` |
| — (after the lanes) | P8-T26 | `app/src-tauri/tests/config_follow_up_end_to_end.rs`, `app/ui/src/demo/**`, `app/ui/tests/demo/**`, `docs/verification/plan-8b.md`, `docs/tasks/P2-T16-manual-checks-on-a-real-desktop.md`, `CONTEXT.md`, `docs/architecture.md`, `README.md`, `CHANGELOG.md`, `changelog.d/**`, version files, `docs/tasks/**` front matter |

Each feature task also adds its own `changelog.d/<name>.<kind>.md`; the names differ.

P8-T14 creates one stub test file per lane that fills stubs (`smoke_8b_{a,c,d,e}.rs`,
`config_stubs_8b_{a,b,c,d,e}.rs`). Each belongs to its lane: the lane's first test author deletes it
in the `test(<id>)` commit, before any stub is filled (Plan 8's Decision 53).

Order: P8-S2 started on `main` at 0.11.0 (the spike is S11; 0.14.0 was not out, so the
orchestrator measures 0.14.0's first chunk before P8-T14); P8-T14 after P8-S2. Then lanes
A, C, D, E and F start at once; lane B branches from lane A's P8-T15 commit once its review has
passed and merges after lane A. Each lane merges after its own final `cargo xtask check` on a rebase
onto `main`. P8-T26 starts after all lanes have merged.

Frozen after P8-T14: `crates/peroun-config/src/{lib,limits,locations,applies}.rs`, `walk_paths` in
`crates/peroun-config/src/scan.rs`, `system_root` in `crates/peroun-config/src/others.rs`,
`crates/peroun-cli/src/plugins.rs`,
`app/src-tauri/src/config/{mod,types,ids,previews,backups}.rs`, the `save_with` key-move branch
in `app/src-tauri/src/config/write.rs`, `app/src-tauri/src/editor/save.rs`,
`app/src-tauri/src/extensions/{commands,core}.rs`, `app/src-tauri/src/profiles.rs`,
`app/src-tauri/src/agents/settings.rs`, `app/src-tauri/src/config/consent.rs` but `shown`, which
lane A owns,
`app/src-tauri/src/lib.rs`, `app/src-tauri/src/state.rs`, `app/ui/src/api.ts`,
`app/ui/src/config/{configApi,limits,types}.ts`, `app/ui/src/config/OtherAgentsTabSlot.tsx`,
`xtask/src/check.rs`, `crates/peroun-config/tests/env_guard.rs`,
`app/src-tauri/tests/config_common/**`, `fixtures/config/**`, every `Cargo.toml`, `Cargo.lock`,
`app/ui/package.json`, `package-lock.json`, `deny.toml`, `typos.toml`, `THIRD_PARTY_NOTICES.md` and
every lazy-chunk budget file; and Plan 8's frozen files that no lane above owns (Plan 8's list, less
`config/confirm.rs`'s `hidden`, which lane A owns). A lane that needs a change there reports it, and
the orchestrator makes it on `main` and rebases the lanes.

Cross-lane facts that hold without shared files:

- Every new IPC command exists from P8-T14, registered in `lib.rs` through `config/mod.rs`, and
  answers `NOT_AVAILABLE` until its lane replaces the stub; the UI lane tests against mocks of
  `config/configApi.ts`, so it waits for no core lane.
- P8-T14 makes these real and tested, so lanes share them: `Plugin.install_path` in `peroun-cli`
  (parsed from `installPath`); the new `ItemKind` and `Category` variants with every `match` arm
  across Plan 8's code; `config::diff::line_diff` moved out of `write.rs` byte for byte (Plan 8's
  diff tests stay green); `confirm::run_text(command, shell)`; `ConfigDeps.keys` and the host's
  `KeyStore` over one `ProfileStore` (`save_key`, `read_key` through `ProfileStore::read_secret`,
  `forget` through `ProfileStore::delete`); `others::system_root`; `ConfigState.rulings`,
  `watch`, `other_ids` and `plugin_files` with their types; `scan::walk_paths` (with its `limit`,
  P8-S2's M3);
  `Backups::replace`; `ExtState::plugin_list_now`; `Plugin.install_path` never serialised.
- P8-T14 wires every call another lane's stub answers, so no lane edits a caller: `overview_with`
  calls `rulings::record` through `OverviewDeps.rulings` (`Some` in `config_overview`, `None` in
  `config_stamps` and Plan 8's tests); every write path in `write.rs`, `files.rs` and `hooks.rs`
  (host) and `editor_save_config_with` calls `rulings::refusal` with the target's level;
  `save_with`, for a
  `Then::MoveKey` preview, runs the hash check, `gate`, `fits`, `move_key::before_write` (with the
  checked bytes), `backups.before` and `write_held` in that order, sends any failure after
  `before_write` through `after_write_failed` and a success through `after_write`; every write
  calls `state.watch.wrote(path)`; the overview's `runnable`
  and `hook_run_with` call `Hook::run_refusal` (the crate's), and the host's own `run_refusal` goes;
  `hook_run_with` passes `Shell.program`'s full path to `confirm_run` and answers `Shell.label`;
  the app's setup calls `watch::start`; every write command, `config_open`, and `editor_open` and
  `editor_save` for a config path call `ensure_rulings`; `editor_open` passes `refused` (the
  rulings' at the level `config_route`'s entry names, then `plugin_items::read_only_line`) to
  `editor_open_routed`; and the eight commands'
  bodies pass their real sources (`ExtState::plugin_list_now` for the plugin listing,
  `AgentState::history`, Plan 6's finder through the new `agents_infos` for `installed`), exactly
  as P8-T14 gives them.
- Stubs until their lane: `rulings::refusal` answers `None` and `record`, `ensure_with` do nothing
  (lane A); `deleted_with` answers an empty list (lane A); `hook_shell` answers `/bin/sh` for
  `Default` and `Bash`, `TEXT_SHELL_REFUSED` for `PowerShell`, and on Windows `TEXT_NO_WINDOWS_RUN`,
  which P8-T14 moves into `run.rs` (lane B);
  `sample_sessions_with` answers none (lane B); `scan_plugin` finds nothing, `follow` and
  `import_specs` none, `skill_files` none, `read_only_line` `None` (lane C); `before_write` answers
  `Ok(())`, `after_write_failed` its error, `after_write` `None` and `move_key_with`
  `NOT_AVAILABLE` (lane D); `Watch::poll_with` does nothing, `wrote` records nothing, `stamps`
  none (lane D); `other_files` none and `masked_lines` the mask for the whole text (lane E).
- `Hook::run_shell`'s stub answers 0.11.0's host rule (no `shell` or `"bash"` runs as `Default`,
  any other `shell` is refused), so lane B's branch point is lane A's reviewed rule, not the stub.
- `fixtures/config/**` (P8-S2: git's headers for synthetic diff pairs, plugin folders and a listing,
  import trees, synthetic session histories with the hook inputs the agent gave for them, other
  agents' files with made-up values) is read-only for every lane; a fixture a lane needs and lacks
  is reported, and the orchestrator adds it on `main`.

## Shared files

Plans 4b, 5b, 6b and 8b are designed at the same time and release one after another (0.12.0 to
0.15.0), so Plan 8b rebases onto the other three. Files another follow-up may also touch:

- `app/src-tauri/src/lib.rs`, `app/src-tauri/src/state.rs` (command and state registration) and
  `app/ui/src/api.ts` (the shared types): P8-T14 adds its lines only; a conflict is resolved by
  keeping every plan's lines.
- `crates/peroun-cli/src/{text,plugins}.rs` (P8-T14, P8-T15), `xtask/src/check.rs` (the test
  home's variables, P8-T14), `app/src-tauri/src/profiles.rs` (one visibility change and
  `read_secret`, P8-T14), `app/src-tauri/src/extensions/{commands,core}.rs` (`plugin_list_now`,
  P8-T14), `app/src-tauri/src/agents/settings.rs` (Plan 6's; P8-T14 adds `agents_infos`, the
  list `agents_list` answers without taking its one-time notice, nothing else) and
  `app/src-tauri/src/editor/save.rs` (Plan 5b's; P8-T14 adds `editor_open_routed`'s
  `refused` argument and `ensure_rulings` in `editor_open` and `editor_save`, nothing else; config
  paths keep routing through `config::write::config_route`).
- Read and called, never edited by Plan 8b: `app/src-tauri/src/agent/host.rs`
  (`AgentHost::history`, `list`, Plan 6b's), `crates/peroun-agents/src/rows.rs` (the agent ids;
  Plan 6b may add rows, which then show "Peroun does not know this agent's files yet"),
  `app/src-tauri/src/extensions/plugins.rs`, `app/ui/src/changes/visible.tsx`.
- The first chunk's room: 0.11.0 left 889 B under the gate (173,191 B of 174,080 B) for the four
  follow-ups; Plan 8b plans
  0 B and P8-S2's M1 measures what 0.14.0 leaves.
- Release files: `CHANGELOG.md`, `changelog.d/**`, version files, `README.md`, `CONTEXT.md`,
  `docs/architecture.md`, `docs/tasks/README.md` (the progress table `cargo xtask tasks` writes),
  `docs/tasks/P2-T16-manual-checks-on-a-real-desktop.md`, `app/ui/src/demo/**` and
  `app/ui/tests/demo/**` (new scene ids only, prefixed `config-`), `typos.toml`, and the spike
  number (`docs/spikes/s11-config-follow-up-probe.md`, P8-S2's; 4b's probe holds S10).

---

### P8-S2: Agent configuration follow-up probe (lane 0, first)

Measurements first: the first chunk of 0.14.0 and the plan cap (M1); the binary growth of the
planned skeleton (M2); the stamp poll's cost at 1 and 64 folders (M3). Then, with the installed
agent run only with a temporary home and config
directory, telemetry and update traffic off and the fake model service on `127.0.0.1` (Plan 8's
P8-S1 Rules 3 to 5): the shells for `shell: "bash"` and `"powershell"` on macOS and Linux, and on
the hosted Windows runner the search for `git`'s `bash.exe`, the fallback and the arguments (E1);
git's function context for synthetic diff pairs (E2); plugin rows, layout, manifest paths, hook
files and the names the agent offers (E3); imports and a skill's other files (E4); a job object
ending a hook's grandchild on the Windows runner, with its timings (E5); history entries against
the hook input the agent gives for the same turn (E6); the files the agent writes itself (E7); each
Plan 6 agent's documented files, read from its maker's pages (E8); keyboard settings (E9); real-app
rows to P2-T16 (E10). Done: the spike document, the fixtures with their README, the rulings
applied.

### P8-T14: Interfaces and room (lane 0, after P8-S2)

Every new type, constant, line, stub, command registration with its exact body, slot and
placeholder; the moves and wiring the cross-lane facts list, in `editor/save.rs` (with Plan 5b),
`profiles.rs`, `backups.rs` and `extensions/` too; `Plugin.install_path`; `walk_paths`; the new
kinds and categories; the test home and guard extended; the `OtherAgentsTab` slot and budget.
**Tests:** `config_limits_match_the_spec`, `ui_limits_match_the_core`,
`named_lists_hold_the_ruled_entries`, `new_config_types_serialise_in_camel_case`,
`new_commands_are_registered`, `new_config_wrappers_invoke_their_commands`,
`initial_code_calls_no_new_config_wrapper`, `other_agents_tab_slot_is_lazy`,
`plugin_list_carries_install_path`, `run_text_names_the_shell`,
`item_kinds_cover_skill_files_and_keybindings`, `config_deps_carry_a_key_store`,
`key_store_round_trips_through_profiles`, `backups_replace_in_place`,
`walk_paths_is_the_stamps_walk`, `move_key_hooks_wrap_the_write`,
`config_ids_never_name_plugin_files_or_unrouted_imports`, `overview_records_rulings_when_given`,
`editor_open_takes_the_refused_line`, `run_confirmation_gets_the_full_path`,
`config_tests_use_their_own_env`, `tests_run_with_their_own_home`; and the per-lane stub tests
(`lane_a_stubs` to `lane_e_stubs`, `smoke_8b_a` to `smoke_8b_e`), which their lanes delete.

### P8-T15: Hidden characters, one run rule and hunk headers (lane A)

Tag characters in `is_invisible_format` and the confirmations calling it alone; `Hook::run_shell`
and `run_refusal`; git's function context in `line_diff`. **Tests:**
`tag_characters_are_invisible_format`, `clean_strips_tag_characters`,
`program_paths_with_tags_are_refused`, `confirmations_show_tags_as_codes_unchanged`,
`run_shell_by_member`, `run_refusal_is_run_shell_err`, `unknown_shells_are_refused_with_the_line`,
`overview_and_run_share_the_rule`, `hunk_headers_match_git`, `function_context_takes_the_old_text`,
`function_context_is_cut_at_a_boundary`, `no_context_before_the_first_line`.

### P8-T16: Read-only levels and deleted files (lane A)

The rulings kept, asked once, cleared and checked on every path; deleted files listed from the
backups folder and restored through the write rule. **Tests:**
`ruled_user_level_refuses_every_path`, `same_file_project_level_is_refused`,
`same_file_leaves_the_user_level_writable`, `user_ruling_clears_from_any_overview`,
`a_ruling_clears_with_the_next_overview`, `ensure_asks_once_before_any_overview`,
`failed_provenance_leaves_the_level_writable`, `ruled_files_open_read_only_in_the_editor`,
`deleted_files_are_listed_from_their_records`, `deleted_list_is_capped`,
`files_outside_the_roots_are_not_listed`, `restore_deleted_creates_through_the_write_rule`,
`restore_deleted_conflicts_when_a_file_appeared`, `restore_deleted_asks_for_code`,
`restore_deleted_refuses_bypass`.

### P8-T17: Test-runs on every system (lane B, after P8-T15)

`hook_shell` per system and kind; `hook_run_with` on Windows and the job object (`run_with` already
runs there); the full path in the confirmation, the label in the answer. **Tests:**
`unix_shells_follow_the_probe`, `no_shell_found_says_so`, `run_answers_name_the_shell`, and on the
hosted Windows runner `windows_git_bash_from_the_variable`, `windows_git_bash_from_git_on_path`,
`windows_git_bash_from_the_install_folders`, `windows_powershell_without_git`,
`windows_powershell_arguments`, `windows_runs_end_their_tree`,
`windows_runs_clean_the_environment_in_any_case`, `windows_runs_stop_at_the_limit`,
`windows_runs_use_a_scratch_folder`, and `config_run_windows.rs`'s three tests kept.

### P8-T18: Samples from a session (lane B)

The sessions a hook reaches; samples from history per event, the matcher rule, caps. **Tests:**
`sessions_listed_by_reach`, `managed_off_and_plugin_hooks_list_none`,
`tool_samples_take_the_newest_matching_call`, `pattern_matchers_take_the_newest_call_and_say_so`,
`prompt_samples_take_the_newest_prompt`, `stop_samples_take_the_newest_answer`,
`other_events_keep_the_recorded_sample`, `samples_keep_scratch_paths`, `session_samples_are_capped`,
`history_read_is_capped`, `no_matching_entry_says_so`, `unknown_session_is_refused`,
`session_samples_keep_the_history_values`.

### P8-T19: Plugin items (lane C)

`scan_plugin` by the documented layout and the manifest's paths; the host's choice of loaded
plugins from Plan 3's listing; read-only rows with `plg-` ids no write path resolves, and masked
hooks. **Tests:**
`manifest_paths_and_default_folders`, `paths_out_of_the_plugin_are_problems`,
`plugin_hooks_from_file_and_inline`, `plugin_caps_hold`, `links_out_of_a_plugin_are_read_only`,
`loaded_plugins_by_scope_enabled_and_folder`, `install_paths_outside_plugins_are_counted`,
`plugin_rows_are_read_only_with_their_id`, `plugin_hooks_are_masked_and_not_runnable`,
`plugins_are_capped`, `failed_listing_is_a_status_line`, `plugin_items_open_read_only`,
`command_names_carry_the_plugin`, `plugin_hook_ids_do_not_run`,
`plugin_item_ids_are_never_written`, `plugin_and_level_items_keep_the_agents_order`.

### P8-T20: Skill files, imports and keyboard settings (lane C)

Skill files listed, routed and saved; imports followed; `keybindings.json` listed, routed, checked
and created. **Tests:** `skill_files_are_listed_and_capped`, `skill_file_links_out_are_read_only`,
`import_specs_skip_code`, `imports_follow_relative_home_and_absolute`,
`import_depth_and_count_caps`, `import_cycles_are_listed_once`, `missing_imports_are_marked`,
`skipped_imports_are_not_followed`, `overview_lists_skill_files_and_imports`,
`outside_imports_do_not_open`, `outside_imports_are_not_read`,
`unrouted_import_ids_are_never_written`, `import_specs_are_masked`,
`import_reads_are_budgeted`, `keybindings_reach_the_stamp`,
`skill_files_route_and_save_with_a_backup`, `skill_file_saves_ask_nothing`,
`skill_file_saves_announce_skills`, `keybindings_are_listed_checked_and_backed_up`,
`keybindings_new_starts_empty`, `ordinary_files_still_save_as_before`.

### P8-T21: Moving a key into a connection profile (lane D)

`move_key_with`, `before_write`, `after_write_failed` and `after_write`: the preview, the keychain
first, the file after, the key out of the backups, every failure said. **Tests:**
`move_offered_for_the_two_names_only`, `preview_removes_the_entry_and_warns`,
`the_value_never_leaves_the_core`, `keychain_first_then_the_file`,
`keychain_failure_writes_nothing`, `keychain_failure_leaves_no_profile`,
`file_failure_keeps_both`, `cancelled_or_invalid_saves_touch_no_keychain`, `only_config_ids_move`,
`gateway_profile_when_the_base_url_passes`, `masked_or_missing_values_are_problems`,
`profile_name_limits_hold`, `moves_reach_sessions_as_environment`,
`moved_key_leaves_no_backup_in_clear`.

### P8-T22: Changes made outside Peroun (lane D)

`stamps` over `walk_paths`; the poll, baselines, settling, categories, reach and notices; Peroun's
own writes kept out. **Tests:** `stamps_cover_what_the_scan_lists`, `baselines_announce_nothing`,
`a_settled_change_is_announced_once`, `unsettled_changes_wait`, `own_writes_are_not_announced`,
`plugin_manager_writes_are_not_outside`, `apply_now_categories_are_dropped`,
`memory_is_not_watched`, `notices_reach_by_folder`,
`one_notice_per_session_per_poll`, `new_session_categories_say_so`,
`deleted_and_new_files_count`, `poll_stops_without_sessions`, `watched_folders_are_capped`,
`watched_files_are_capped`, `the_user_level_is_walked_once`.

### P8-T23: Other agents' files (lane E)

`AGENT_FILES` as P8-S2 rules it; `other_files`; `masked_lines`; the host's listing and text.
**Tests:** `agent_files_from_a_synthetic_home`, `overrides_by_variable`,
`system_files_below_the_given_root`,
`secret_only_files_are_never_listed`, `masked_json_values`, `masked_toml_and_env_lines`,
`masks_follow_the_word_rule`, `other_files_are_capped`, `other_agents_list_for_a_folder`,
`everywhere_lists_user_and_system`, `other_text_is_masked_and_capped`, `non_text_files_say_so`,
`other_ids_are_never_written`, `undocumented_agents_say_so`, `installed_follows_plan_6`.

### P8-T24: The view's new rows and the other agents tab (lane F)

Plugin rows, skill and import expanders, the Keyboard group, plugin hooks, deleted files, the lazy
`OtherAgentsTab` with its text pane, read-only levels. **Tests:** `plugin_rows_show_their_plugin`,
`skill_rows_expand_to_files`, `instruction_rows_expand_to_imports`,
`keyboard_group_lists_keybindings`, `plugin_hooks_have_no_controls`,
`deleted_files_list_and_restore_through_review`, `other_agents_tab_lists_agents_and_files`,
`other_text_pane_is_inert`, `other_agents_tab_is_lazy`,
`plugin_items_ask_on_open_and_refresh_only`, `read_only_levels_disable_forms`.

### P8-T25: Session samples, key moves and the shell in the UI (lane F)

The test-run panel's sample source and the shell in its result; the Environment form's key move.
**Tests:** `sample_source_lists_sessions`, `choosing_a_session_fills_the_sample`,
`sample_errors_keep_the_recorded_sample`, `run_result_names_the_shell`,
`move_key_offered_on_the_two_entries`, `move_key_asks_a_name_and_reviews`,
`move_key_never_sends_a_value`, `refusals_show_their_line`.

### P8-T26: Verification and 0.15.0 (after the lanes)

- [ ] Gates on merged `main`; the cross-lane tests (`outside_change_reaches_the_right_session_once`,
  `outside_keybindings_change_is_not_announced`, `own_save_is_announced_once_only`,
  `moved_key_reaches_the_profile_then_leaves_the_file`,
  `ruled_level_refuses_forms_hooks_and_editor`, `plugin_items_from_the_fake_listing`, and on the
  hosted Windows runner `windows_test_run_end_to_end`); bundle and binary tables against 0.14.0.
- [ ] Demo scenes for plugin rows, imports, the other agents tab, a session sample, a key move and
  deleted files; headless checks at three sizes in both themes; no new chunk at start; no request
  outside the app; findings fixed in one wave.
- [ ] `docs/verification/plan-8b.md`; P2-T16 manual checks; `CONTEXT.md`, architecture, README.
- [ ] Changelog; version 0.15.0; push, tag `v0.15.0`, release workflow, tap, bucket, README links.

## Deferred

`P8-T27` (planned): the parts the spec moves out (other secret variables in a profile; agents that
do not document their files) and its What is left (editing other agents' files, plugin hook
test-runs, samples for the other events, notices for apply-now changes).
