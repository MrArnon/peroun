# Agent Configuration Implementation Plan (Plan 8)

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development to
> implement this plan task by task, with the blind-test protocol. Each task's status and its full
> detail live in `docs/tasks/<id>-<slug>.md`; this plan carries the rules shared by all of them.

**Goal:** one place in Peroun to view and change the configuration that applies to every session of
the default agent: each level (managed, command line, local, project, user) in its precedence, the
effective value of each setting with the level it comes from, forms for permissions, environment,
model, status line, output style and hooks, hooks turned off and on and test-run with sample input,
instructions, memory, agents, commands, skills and output styles opened in Peroun's editor, and
every save checked, shown as a diff, confirmed natively when it changes a command, backed up and
announced to the open sessions it reaches. Release 0.11.0.

**Architecture:** a new pure crate, `peroun-config`, knows the locations, scans the levels, parses
settings files with spans and edits them in place, checks shapes and front matter, finds hooks and
commands and masks secret values. The host's `config/` folder hands the webview ids instead of
paths, holds previews of the exact bytes to write, applies a config write rule built on Plan 5's
(roots, hash conflicts, atomic replace through `peroun-edit`), asks native confirmations, keeps
backups and turned-off hooks, runs hook test-runs in a scratch folder, and posts notices to open
sessions. The sidecar answers which level sets which key through the agent library's own merge.
The UI adds an activity bar view with Settings, Hooks and Files tabs, lazy forms, a lazy hook
editor and a lazy review dialog that the editor also uses before saving a config file.

**Tech stack:** as before; one new Rust crate, `peroun-config`, with dependencies already in the
lock; nothing new in the sidecar or the UI.

**Spec:** `docs/specs/2026-12-30-agent-configuration.md` (decided under the owner's delegation, with
its [Decisions](../specs/2026-12-30-agent-configuration.md#decisions),
[Research](../specs/2026-12-30-agent-configuration.md#research) and
[Limits](../specs/2026-12-30-agent-configuration.md#limits)).

## Global Constraints

- In-app and public text names no brand or product; the agent is "the agent", and its files, keys,
  commands and paths appear in code style. Tests use synthetic names (`alpha/`, `beta-project/`,
  `reviewer.md`) and synthetic content made by the tests or committed under `fixtures/config/` by
  P8-S1.
- Initial JS ≤ 170 KiB gzip -9 (174,080 B) and CSS ≤ 20 KiB (the bundle budget gate). P8-T02 first
  moves `PermissionCard` and `MessageActions` into lazy chunks (P8-S1's M1: 173,601 B to
  172,684 B); the plan then adds at most 768 B of initial JS (about 450 B in P8-T02, 300 B in
  P8-T11); the shares are guidance, the gate and the plan cap, 173,452 B (the moved build plus
  768 B), bind. Every new view is a lazy chunk with a
  file in `app/ui/lazy-chunks.d/`, all added by P8-T02.
- No network calls or telemetry by the app. No test runs the real agent, reaches a model or reads
  the owner's config directory, home folder or a managed folder: tests build their own `Env` and
  roots under temporary folders, and the sidecar tests inject `resolve`. Only P8-S1 runs the real
  agent, with a temporary home and config directory and the fake model service on `127.0.0.1`.
- Every config write goes through the config write rule (spec Section 8): canonical path inside the
  config directory, a known folder's `.claude/` or its two instruction files; never `.git`, never a
  managed folder, never through a link out of a root; the hash checked again at the write; a
  backup first. The webview names files by ids only.
- Every code key (spec Research: commands, loader and shell variables, plugin and server switches,
  allow rules, `acceptEdits`, and the Markdown fields that run commands or skip prompts), added or
  changed, is confirmed in a native dialog in the core that shows it in full, "Cancel" first, on
  every path that writes, whichever way the file was opened; the webview's review dialog never
  stands in. A hook test-run is confirmed the same way every time.
- The mode that skips every permission prompt (`bypassPermissions`) is never offered and never
  written by Peroun on any path; a write that would set or change a permission-mode key to it is
  refused in the core with the spec's fixed line (Decision 14).
- Every host entry point a test or another lane calls is a function P8-T02 declares with its exact
  signature and dependencies as arguments; each consuming task copies the signature verbatim into
  its Interfaces section (spec Decision 37).
- Secret values (spec Section 4's tests) never reach the webview, a log, a `Debug` output, an error
  or a diff unmasked.
- Text from files renders as text nodes; hidden bidirectional characters show as visible marks.
- Light and dark from existing tokens; AA contrast; colour never the only signal; WAI-ARIA patterns
  for tabs, switches, dialogs and the drill-down; visible focus; animation only without
  `prefers-reduced-motion: reduce`.
- macOS, Windows and Linux; OS-specific code only in `#[cfg]` modules; paths through `Path` and
  `node:path`; CRLF tolerated.
- The owner's window rule holds for every check: no app window, no visible browser, no `open -a`,
  no built app binary run; the browser checks run headless, and anything needing a real window is a
  P2-T16 row.
- No lane edits a file the "Frozen after P8-T02" list below names.
- Each feature task adds the changelog fragment its task file names.
- Commits: `test(<id>): …`, then `feat(<id>): …`; signed off (`-s`) with the `Co-Authored-By`
  trailer the orchestrator's instructions name; identity MrArnon `<max.polyakov.vrn@gmail.com>`
  only. Never `git stash`, never amend, never `--no-verify` (test authors in sparse trees excepted),
  always explicit pathspecs. Full SHAs in task front matter.
- Comments say why, briefly; no task ids in code, comments or test names.
- Hosted runners are slow: every timing assertion allows at least five times the measured time, and
  none is under 2 s, except the limits under test, which are checked with injected clocks.

## Review Focus

1. Nothing is written outside the config write rule's roots: every root accepted, every path
   outside refused, links out of a root, `.git`, managed folders and a folder no longer known
   refused, checked again at each write (P8-T05 `paths_outside_the_roots_are_refused`,
   `links_out_of_a_root_are_refused`, `managed_folders_are_refused`,
   `a_folder_no_longer_known_is_refused`).
2. What the owner reviewed is what is written: previews hold the exact bytes, a changed file
   answers a conflict, and the checks run again on the bytes written (P8-T05
   `previews_hold_the_exact_bytes`, `save_checks_the_hash_again`, `checks_run_again_at_the_save`).
3. Every code key, added or changed by a form, a switch, a restore, a new file or an editor save
   (from the view or the file tree), asks in a native dialog first; a cancelled dialog writes
   nothing; a hook test-run asks every time (P8-T03 `code_keys_of_every_class_are_found`,
   `new_code_ignores_moves_and_removals`, P8-T05 `new_commands_need_confirmation`,
   `cancelled_dialogs_change_nothing`, `file_tree_saves_of_config_files_are_checked`, P8-T06
   `turning_on_restores_after_confirmation`, `test_runs_ask_every_time`, P8-T12
   `editor_save_of_a_config_file_is_backed_up_and_announced`,
   `file_tree_save_of_a_config_file_is_checked_end_to_end`).
4. `bypassPermissions` is never written on any path, and one already in a file survives other
   edits byte for byte (P8-T03 and P8-T05 `default_mode_bypass_is_never_written`, P8-T09
   `default_mode_never_offers_bypass`).
5. No secret value reaches the webview: masked in settings rows, effective values, diffs, errors,
   test-run output and `Debug`, whole values and secret-looking words inside any string; a
   settings file holding one never opens as text in the viewer or the editor, however it was
   opened; a hidden value is only kept, moved, removed or replaced, and a mask is never sent back
   (P8-T03 `secret_names_and_values_are_masked`, `masked_text_hides_every_secret`,
   `embedded_secrets_are_masked_by_word`, `debug_holds_no_value`, P8-T04
   `overview_never_answers_a_secret`, P8-T12 `hook_rows_name_their_file`, P8-T05
   `settings_with_secrets_do_not_open_as_text`,
   `config_settings_with_secrets_never_reach_the_viewer`,
   `hidden_values_are_kept_or_replaced`, `masks_are_never_sent_back`, P8-T06
   `kept_commands_and_fixed_matchers`, `test_run_output_is_masked`, P8-T07
   `resolve_answers_key_paths_only`).
6. Form edits change only what they name: unknown keys, indentation, line ends, a BOM and the final
   line end survive; `apply` refuses an edit whose result means something else (P8-T03
   `unknown_keys_survive_byte_for_byte`, `line_ends_and_final_newline_are_kept`,
   `apply_refuses_an_edit_that_means_something_else`).
7. A test-run is as contained as it says and no more is claimed: an empty scratch folder removed
   after, an
   environment without secrets, profile or session variables or agent sockets, the time limit
   ending the whole group, a held output never holding the run, output caps; the dialog and panel
   say it is not a sandbox (P8-T06 `test_runs_use_a_scratch_folder`,
   `test_runs_clean_the_environment`, `test_runs_stop_at_the_limit`,
   `a_held_output_never_holds_the_run`, `test_run_output_is_capped`, P8-T10
   `run_panel_says_it_is_not_a_sandbox`).
8. Every row of the Limits table is a named constant (`config_limits_match_the_spec`,
   `ui_limits_match_the_core`) with a test at N and N + 1 (P8-T03
   `setting_limits_hold_at_n_and_n_plus_one`, P8-T04 `scan_caps_hold`, P8-T05
   `previews_expire_and_are_capped`, `backups_are_pruned_by_count_and_bytes`, P8-T06
   `hook_limits_hold_at_n_and_n_plus_one`, `sample_must_parse_and_fit`, P8-T07
   `resolve_caps_hold`).
9. Backups are made before every replace, delete and restore, never inside a write root, pruned by
   count and bytes without losing the newest, and a restore goes through the write rule with its
   checks and confirmations (P8-T05 `backups_are_made_before_each_write`,
   `backups_stay_out_of_the_config_dir`, `pruning_keeps_the_newest_backup`,
   `restore_goes_through_the_write_rule`).
10. Turned-off hooks are never lost by Peroun: a record is written only after the save that removed
   the hook, and removed only after the save that restored it (P8-T06
   `turning_off_removes_and_records`, `turning_on_restores_after_confirmation`).
11. Precedence comes from the agent's merge, with the documented order as a stated fallback, and
    the managed level is read-only everywhere (P8-T04 `effective_rows_name_their_level`,
    `provenance_missing_falls_back_to_the_documented_order`, P8-T07
    `provenance_goes_through_the_sidecar`).
12. Notices reach exactly the open default-agent sessions a write affects, once, saying restart or
    now by the probe's table (P8-T07 `sessions_reached_by_level_and_folder`,
    `other_agents_get_no_notice`, `one_notice_per_session_per_write`).
13. Editor saves of files under no config location are unchanged from 0.9.0, and every file under
    one is saved through the config rule whatever its origin; a relative open from a config tab
    reaches nothing (P8-T02 `editor_and_viewer_are_routed`,
    `relative_opens_from_a_config_tab_reach_nothing`, P8-T11 `ordinary_files_save_as_before`,
    P8-T05 `editor_saves_of_config_ids_are_checked`, `file_tree_saves_of_config_files_are_checked`).
14. No test touches the owner's configuration: the guard and the test home
    (`config_tests_use_their_own_env`, `tests_run_with_their_own_home`), and no test runs the real
    agent or a model.
15. None of the new chunks loads at start; initial JS ends within the plan cap (P8-T02
    `config_slots_are_lazy`, `initial_code_calls_no_config_wrapper`, P8-T08 `config_view_is_lazy`,
    P8-T09 `forms_and_review_are_lazy`, P8-T10 `hook_editor_is_lazy`, P8-T11
    `editor_loads_no_config_chunk_for_ordinary_files`, P8-T12's fresh-load network check and bundle
    table).
16. Text from config files, hook commands and outputs renders inert, with visible marks for hidden
    characters (P8-T08 `config_text_is_inert`, P8-T10 `hook_commands_are_code_text`).
17. Widening by removal and unknown modes ask natively: a lost guard (`disableAllHooks`, a deny or
    ask rule, an asking mode) on every path, a delete included, and any mode off `ASKING_MODES`
    (P8-T03 `guards_are_found_and_lost`, `unknown_mode_values_ask`; P8-T05
    `guard_removals_need_confirmation`, `unknown_modes_need_confirmation`).
18. The native confirmation shows the exact text, never masked, and within its cap, measured on
    the one pure function that builds it (P8-T02 `confirm_text_has_its_shape`,
    `confirm_fits_counts_characters_and_lines`; P8-T05 `new_commands_need_confirmation`,
    `long_confirmations_are_refused`).
    Plan 3's plugin switch asks the same confirmation before turning a plugin on (P8-T02
    `turn_on_plugin_asks_the_code_confirmation`; P8-T05 `turning_a_plugin_on_asks_first`).
19. Files the agent reads but the view does not list are routed by shape: nested `.claude/`
    folders, deep commands, a skill's other files (P8-T05
    `file_tree_saves_of_nested_claude_files_are_checked`, `unplaced_config_files_open_read_only`).
20. Stub tests live in per-lane files, each deleted by its lane's first test author; no frozen test
    asserts a stub (P8-T02's Tests).

## Owner decisions

The owner set the scope (`docs/tasks/P8-T01-agent-configuration-across-sessions.md`) and delegated
every other call on 2026-12-27. The spec's
[Decisions](../specs/2026-12-30-agent-configuration.md#decisions) record each as decision — why —
cost if wrong, among them other agents' configuration left to Plan 8b (Decision 24). P8-S1's
rulings amend the spec, this plan and the task files before the lanes start.

## Lanes

The lanes run in parallel worktrees after P8-T02, except lanes B and C, which branch from lane A's
reviewed P8-T03 commit (they build on its documents and checks), and lane F, which branches from
lane E's reviewed P8-T09 commit (it uses the review dialog). No two lanes edit the same file; tasks
within a lane run in the order listed, and `depends_on` records that order.

| Lane | Tasks, in order | Files the lane owns |
| --- | --- | --- |
| 0 — probe and interfaces | P8-S1 → P8-T02 | `docs/spikes/s9-config-probe.md`, `fixtures/config/**`, `spike/p8/**` (ignored); then the files P8-T02 lists |
| A — documents | P8-T03 | `crates/peroun-config/src/{document,check,mask,front}.rs`; tests: new `crates/peroun-config/tests/{document,check,mask,front}.rs`; deletes `crates/peroun-config/tests/smoke_a.rs` |
| B — writing and hooks (after P8-T03) | P8-T05 → P8-T06 | `app/src-tauri/src/config/{write,previews,backups,consent,files,hooks,off,run}.rs`, `crates/peroun-config/src/hooks.rs`, the `create` function in `crates/peroun-edit/src/save.rs`, the plugin switch's one call in `app/src-tauri/src/extensions/plugins.rs`, the ADR P8-T02 placed; tests: new `app/src-tauri/tests/{config_write,config_backups,config_editor_paths,config_hooks,config_run}.rs`, `crates/peroun-config/tests/hooks.rs`, `crates/peroun-edit/tests/create.rs`; deletes `crates/peroun-config/tests/smoke_b.rs` and `app/src-tauri/tests/config_stubs_b.rs`; updates Plan 3's tests that turn a plugin on (`app/src-tauri/tests/{ext_plugins,ext_jobs,ext_folders,e2e_extensions}.rs`) |
| C — scan and overview (after P8-T03) | P8-T04 | `crates/peroun-config/src/scan.rs`, `app/src-tauri/src/config/overview.rs`; tests: new `crates/peroun-config/tests/scan.rs`, `app/src-tauri/tests/config_overview.rs`; deletes `crates/peroun-config/tests/smoke_c.rs` and `app/src-tauri/tests/config_stubs_c.rs` |
| D — provenance and notices | P8-T07 | `sidecar/src/claude/config.ts` (below its constants), `crates/peroun-config/src/applies.rs`, `app/src-tauri/src/config/{provenance,notice}.rs`, the `post_notice` method in `app/src-tauri/src/agent/host.rs`; tests: new `sidecar/tests/config-resolve.test.ts`, `crates/peroun-config/tests/applies.rs`, `app/src-tauri/tests/config_notice.rs`, `app/src-tauri/tests/fake-sidecar-config.mjs`; deletes `crates/peroun-config/tests/smoke_d.rs`, `app/src-tauri/tests/config_stubs_d.rs` and `sidecar/tests/config-stubs-d.test.ts` |
| E — the view and forms | P8-T08 → P8-T09 | `app/ui/src/config/{ConfigView,ConfigForms,ConfigDiff}.tsx`, `app/ui/src/config/{view,forms}/**`, `app/ui/src/config/config.css`; tests: new `app/ui/tests/{config-view,config-forms}/**` |
| F — hooks UI, editor and restart (after P8-T09) | P8-T10 → P8-T11 | `app/ui/src/config/HookEditor.tsx`, `app/ui/src/config/hooks/**`, `app/ui/src/config/hooks.css`, the editor mount in `app/ui/src/viewer/ViewerView.tsx`, `app/ui/src/workspace/session-menu/SessionMenu.tsx`, the restart path in `app/ui/src/workspace/Workspace.tsx`; tests: new `app/ui/tests/{config-hooks,config-editor}/**` |
| — (after the lanes) | P8-T12 | `app/src-tauri/tests/config_end_to_end.rs`, `app/ui/src/demo/**`, `app/ui/tests/demo/**`, `docs/verification/plan-8.md`, `docs/tasks/P2-T16-manual-checks-on-a-real-desktop.md`, `CONTEXT.md`, `docs/architecture.md`, `README.md`, `CHANGELOG.md`, `changelog.d/**`, version files, `docs/tasks/**` front matter |

Each feature task also adds its own `changelog.d/<name>.<kind>.md`; the names differ.

P8-T02 creates one stub test file per lane that fills stubs (`smoke_{a,b,c,d}.rs`,
`config_stubs_{b,c,d}.rs`, `config-stubs-d.test.ts`). Each belongs to its lane, not to the frozen
set: the lane's first test author deletes it in the `test(<id>)` commit, before any stub is filled,
so no lane turns another's test red and implementers never edit a test (spec Decision 53).

Order: P8-S1 starts on `main` after Plan 7's release; P8-T02 after P8-S1. Then lanes A, D and E
start at once; lanes B and C branch from lane A's P8-T03 commit once its review has passed and merge
after lane A has merged; lane F branches from lane E's P8-T09 commit the same way. Every function a
lane calls in another lane's file exists as a compiled stub from P8-T02, so no lane waits for
another except by the branch points above. Each lane merges after its own final `cargo xtask check`
on a rebase onto `main`. P8-T12 starts after all lanes have merged.

Frozen after P8-T02: `sidecar/src/{protocol,server,main,mock-backend}.ts`, the constants at the top
of `sidecar/src/claude/config.ts`, `sidecar/package.json`, `fixtures/config/**`,
`app/ui/src/api.ts`, `app/ui/src/agent-types.ts`, `app/ui/src/config/{configApi,limits,types}.ts`,
`app/ui/src/config/{ConfigViewSlot,ConfigFormsSlot,HookEditorSlot,ConfigDiffSlot}.tsx`,
`app/ui/src/workspace/{ActivityBar,Sidebar}.tsx`, `app/ui/src/ui/icons.tsx`,
`app/ui/src/editor/{EditorView.tsx,types.ts}`, `app/ui/src/viewer/{types,openFile}.ts`,
`app/ui/src/workspace/session-menu/SessionMenuSlot.tsx`, `app/ui/vite.config.ts`,
`app/ui/tests/helpers/**`, `app/src-tauri/src/lib.rs`,
`app/src-tauri/src/config/{mod,types,ids,confirm}.rs`, `app/src-tauri/src/extensions/consent.rs`,
`app/src-tauri/src/viewer/{access,read}.rs`, `app/src-tauri/src/editor/{mod,save}.rs`,
`app/src-tauri/src/agent/{mod,commands}.rs`, `app/src-tauri/src/agent/host.rs` (all but the body of
`post_notice`, lane D's), `app/src-tauri/src/state.rs`, `app/src-tauri/src/profiles.rs`,
`xtask/src/check.rs`, `app/ui/tests/design/icons.test.tsx`,
`crates/peroun-config/src/{lib,limits,locations}.rs`, `crates/peroun-edit/src/{lib,text}.rs`,
`crates/peroun-cli/src/mcp.rs`, every `Cargo.toml`, `Cargo.lock`, `app/ui/package.json`,
`package-lock.json`, `deny.toml`, `typos.toml`, `THIRD_PARTY_NOTICES.md`, `docs/adr/README.md` and
every lazy-chunk budget file. A lane that needs a change there reports it, and the orchestrator
makes it on `main` and rebases the lanes.

Cross-lane facts that hold without shared files:

- Every new IPC command exists from P8-T02, registered in `lib.rs` through `config/mod.rs`, and
  answers `NOT_AVAILABLE` until its lane replaces the stub; `config/resolve` is routed in
  `server.ts` and answers "Not available yet" until lane D. UI lanes test against mocks of
  `config/configApi.ts`, so no UI task waits for the core or the sidecar.
- `peroun-config`'s `limits.rs` holds every limit of the spec's Limits table that is not the host's
  or the sidecar's, as a named constant; `app/src-tauri/src/config/types.rs` the host's;
  `sidecar/src/claude/config.ts` the sidecar's; `app/ui/src/config/limits.ts` mirrors the ones the
  forms check. No lane restates a number.
- `peroun_config::locations` (`roots`, `memory_dir`, `managed_dirs`) and the host's `config/ids.rs`
  (`ConfigIds::issue`, `entry`, `pin`, with `ConfigEntry` naming path, level, kind and folder) are
  real and tested from P8-T02, so lanes B, C and D share them. Every root comes from
  `AgentHost::agent_env` (real from P8-T02), never `Env::current()`.
- Every host function a test or another lane calls is declared in P8-T02's Interfaces with its
  exact signature (`ConfigDeps`, `OverviewDeps`, `RunInput`, an `AgentHost` as arguments), and the
  consuming task's Interfaces section copies it verbatim; no task says "as P8-T02 placed them"
  without the signatures.
- `peroun-config`'s `lib.rs` declares `document`, `check`, `mask`, `front`, `scan`, `hooks` and
  `applies` from P8-T02, each a stub with its types: `parse` answers an error, `apply` refuses,
  `settings` and `check_markdown` find no problem, `mask` hides every string, `scan` finds nothing,
  `hooks_of` lists none, `applies` answers `Restart` and `changed` answers `[Other]`. Lane A's
  stubs are real before lanes B and C branch; lanes D and E never need them. `code_keys`,
  `new_code`, `bypass_set` and `mask_words` are lane A's, so lane B's confirmations and refusals
  and lane C's masked rows rest on them.
- `peroun_edit::save::create` exists as a stub answering `EditError::Failed` until lane B, and
  `EditError::Exists` exists for it.
- `ViewerState::admit_config(path)` (the file its own root) and `Origin::Config` are real from
  P8-T02, and so are `editor_open_routed`, `editor_save_routed` and `viewer::read::text_allowed`,
  which send every file `config::write::config_route` names to lane B's config branch and every
  other to Plan 5's code unchanged; until lane B, `config_route` and `text_refused` answer `None`
  and a `Config` id cannot be saved.
- `config::notice::{reached, reach_of, announce_with, announce}` and
  `config::provenance::{resolve_with, resolve}` exist as stubs (nothing posted, zeros, an `Err`
  with "Not available yet") until lane D; lane B's previews and saves take `announce` as a closure
  in `ConfigDeps` and call `reach_of`, lane C's overview takes `provenance` as a closure in
  `OverviewDeps`, and P8-T12's cross-lane tests pass the real ones.
- `AgentHost::post_notice(key, text)` is a stub that does nothing until lane D.
- `config/configApi.ts` holds every config wrapper; only the lazy views import it. Initial code
  calls no config wrapper: the activity bar item and the slot load the view.
- `EditorProps.beforeSave` is real from P8-T02 (an editor with it awaits it before each save and
  saves only on `true`); lane F's viewer passes it for tabs whose `OpenFileOptions.config` is set.
- `SessionMenu` takes `onRestart` from P8-T02's slot, which passes the workspace's handler; lane F
  fills the menu item and the workspace's restart of an open session.
- The review dialog `ConfigDiff` takes `{ preview, busy, outcome, onSave, onCancel }` (P8-T02's
  slot types); lane E writes it, and lane F's hook editor and editor wiring open it through
  `ConfigDiffSlot`.
- `fixtures/config/**` (P8-S1: sample hook inputs per event, settings files of every shape the
  probe met, a provenance answer recorded from the library, front matter samples) is read-only for
  every lane; a fixture a lane needs and lacks is reported, and the orchestrator adds it on `main`.

---

### P8-S1: Agent configuration probe (lane 0, first)

Measurements first: the room in the first chunk of the release Plan 8 starts from and the planned
chunks, with the parts to move (M1); the binary growth of `peroun-config` (M2). Then, with the
installed agent run only with a temporary home and config directory, telemetry and update traffic
off and the fake model service on `127.0.0.1` (E0): which files at which locations the agent reads,
by marker strings found in the requests the fake service logs (E1); precedence of settings, lists
and hooks between user, project and local, and with a managed file in the Linux container (E2);
the library's `resolveSettings` answer for those layouts (E3); what reaches a running session and
what needs a restart, and that a resumed session reads everything again (E4); each hook event's
input recorded by a hook that saves its standard input, the shell hooks run through on each system,
and exit code meanings (E5); duplicate keys and an invalid settings file as the agent treats them
(E6); the commands keys, the built-in output styles and the front matter fields per kind (E7);
the scan, parse and apply costs on large synthetic trees (E8); the real-app rows to P2-T16 (E9).
Done: the spike document, `fixtures/config/**` with its README, and the rulings applied to the
spec, this plan and the tasks.

### P8-T02: Interfaces and room (lane 0, after P8-S1)

Every type, constant, line, stub, command registration, method route, slot and placeholder view;
the room move M1 names; `peroun-config`'s skeleton with `limits.rs` and `locations.rs` real; the
host's `config/ids.rs` and `config/confirm.rs` (the code confirmation's text and its cap) real;
every host entry point's signature as a stub; `Origin::Config` and
the editor and viewer routing; `AgentHost::agent_env` and `LiveSession.model`; the test home;
`EditorProps.beforeSave`; the activity bar item and the 27th icon; the public secret tests in
`peroun-cli`; chunk names and budgets; the ADR placeholder.
**Tests:** `config_limits_match_the_spec`, `ui_limits_match_the_core`,
`config_tests_use_their_own_env`, `roots_follow_the_config_dir`, `managed_folders_per_system`,
`memory_dir_uses_the_slug`, `config_ids_map_to_entries`, `config_ids_are_capped`,
`tests_run_with_their_own_home`, `code_key_lists_hold_the_ruled_minimum`,
`relative_opens_from_a_config_tab_reach_nothing`, `editor_and_viewer_are_routed`,
`agent_env_is_the_hosts`, `icon_set_is_within_its_cap`,
`config_types_serialise_in_camel_case`, `confirm_text_has_its_shape`,
`confirm_fits_counts_characters_and_lines`, `turn_on_plugin_asks_the_code_confirmation`,
`config_resolve_is_routed`,
`config_origin_is_recorded`, `secret_tests_are_public`,
`activity_bar_shows_agent_configuration`, `config_slots_are_lazy`,
`config_wrappers_invoke_their_commands`, `initial_code_calls_no_config_wrapper`,
`before_save_gates_the_save`, `invalid_and_cancelled_outcomes_are_not_saved`,
`session_menu_slot_passes_on_restart`; and the per-lane stub tests (`lane_b_stubs_answer_not_available`,
`lane_c_stubs_answer_not_available`, `lane_d_stubs_answer_not_available`, `post_notice_is_a_stub`,
`config_resolve_answers_not_available_yet`, `smoke_a` to `smoke_d`), which their lanes delete.

### P8-T03: Settings documents, checks and masking (lane A)

The span parser and in-place edits with the re-parse check; duplicate keys, depth and size; the
checks of every key the forms edit and of hook shapes; the commands a file makes the agent run;
masking of values, of secret-looking words inside strings and of whole texts; the code keys of
settings and Markdown and the refusal of the mode that skips every prompt; front matter parsing and
its rules. **Tests:**
`spans_cover_every_value`, `set_replaces_only_the_value`, `new_members_use_the_file_indent`,
`remove_takes_its_comma`, `insert_and_remove_at_in_lists`, `move_keeps_the_item_bytes`,
`line_ends_and_final_newline_are_kept`,
`bom_is_kept`, `unknown_keys_survive_byte_for_byte`,
`apply_refuses_an_edit_that_means_something_else`, `depth_and_size_are_capped`,
`duplicate_keys_are_found`, `parse_errors_name_line_and_column`, `edited_keys_are_checked`,
`setting_limits_hold_at_n_and_n_plus_one`, `unknown_keys_are_listed_not_checked`,
`code_keys_of_every_class_are_found`, `loader_names_match_in_any_case`,
`unknown_mode_values_ask`, `guards_are_found_and_lost`, `new_code_ignores_moves_and_removals`,
`default_mode_bypass_is_never_written`, `embedded_secrets_are_masked_by_word`,
`secret_names_and_values_are_masked`, `masked_text_hides_every_secret`,
`debug_holds_no_value`, `front_matter_rules`, `agents_need_name_and_description`,
`front_matter_caps`.

### P8-T04: Scan and overview (lane C, after P8-T03)

`scan` over the roots with names, namespaces, descriptions, caps, links out of a root and
shadowing; the host's `config_overview` composing levels, items with ids, masked settings,
effective rows from the provenance (or the documented order), hooks, and the command line level
from the open session. **Tests:** `items_of_every_kind_and_level`,
`commands_carry_their_namespace`, `skills_are_folders_with_skill_md`,
`memory_files_are_listed_per_project`, `scan_caps_hold`, `unreadable_entries_are_counted`,
`links_outside_a_root_are_read_only`, `descriptions_are_cleaned_and_cut`,
`shadowed_items_name_the_winner`, `rules_folders_follow_the_probe`, `overview_shapes`,
`overview_masks_settings`, `overview_needs_a_known_folder`, `effective_rows_name_their_level`,
`provenance_missing_falls_back_to_the_documented_order`,
`command_line_level_from_the_live_session`, `overview_never_answers_a_secret`,
`names_ignore_case_where_the_system_does`, `config_dir_follows_the_agent_env`,
`another_config_dir_is_read_only`, `everywhere_resolves_at_a_scratch_folder`,
`same_file_tiers_show_once`, `env_model_outranks_model`,
`partly_masked_values_are_marked`, `all_hooks_off_lists_every_level`,
`stamps_change_only_with_files`.

### P8-T05: Config write rule, files and backups (lane B, after P8-T03)

The roots and refusals; previews of exact bytes with their cap and lifetime; the save with the
hash checked again and the checks run again; native confirmations for commands and secret values;
create, delete and the templates; backups, their pruning and restores; `config_open` with the
`Config` origin and the editor's save of such ids; extra folders through the core's dialog; Plan 3's
plugin switch asking the code confirmation before it turns a plugin on; the ADR.
**Tests:** `every_root_is_writable`, `paths_outside_the_roots_are_refused`,
`links_out_of_a_root_are_refused`, `git_folders_are_refused`, `managed_folders_are_refused`,
`a_folder_no_longer_known_is_refused`, `previews_hold_the_exact_bytes`,
`previews_expire_and_are_capped`, `save_checks_the_hash_again`, `checks_run_again_at_the_save`,
`new_commands_need_confirmation`, `removed_commands_ask_nothing`,
`cancelled_dialogs_change_nothing`, `secret_values_need_confirmation`, `create_never_replaces`,
`settings_files_are_created_private`, `folders_are_created_one_level_at_a_time`,
`new_items_use_their_templates`, `names_are_checked`, `deletes_keep_a_backup`,
`skills_with_other_files_are_not_deleted`, `backups_are_made_before_each_write`,
`equal_backups_are_not_repeated`, `backups_are_pruned_by_count_and_bytes`,
`restore_goes_through_the_write_rule`, `backups_stay_out_of_the_config_dir`,
`one_config_write_at_a_time`, `config_open_grants_config_origin`,
`settings_with_secrets_do_not_open_as_text`, `editor_saves_of_config_ids_are_checked`,
`form_edits_keep_line_ends`, `hidden_values_are_kept_or_replaced`,
`default_mode_bypass_is_never_written`, `masks_are_never_sent_back`, `masked_rules_move_and_remove`,
`file_tree_saves_of_config_files_are_checked`,
`config_settings_with_secrets_never_reach_the_viewer`,
`editor_saves_take_the_writer_lock`, `local_level_holds_settings_and_instructions`,
`pruning_keeps_the_newest_backup`, `guard_removals_need_confirmation`,
`unknown_modes_need_confirmation`, `long_confirmations_are_refused`,
`turning_back_on_lists_hooks_to_fit`, `turning_a_plugin_on_asks_first`,
`plugin_on_change_names_the_entry`, `unparsed_old_files_hold_no_code`, `file_tree_saves_of_nested_claude_files_are_checked`,
`unplaced_config_files_open_read_only`.

### P8-T06: Hooks and test-runs (lane B)

`hooks_of` and the hook edits; add, edit, remove; off and on through `agent-config.json` records;
the all-hooks switch; sample inputs from the fixtures; the test-run runner with its confirmation,
scratch folder, cleaned environment, limit, caps and outcome. **Tests:**
`hooks_are_listed_with_ids`, `unknown_events_and_types_are_kept`,
`new_hooks_join_their_matcher_group`, `edits_change_only_that_hook`,
`kept_commands_and_fixed_matchers`,
`test_runs_read_the_hook_at_run_time`, `a_held_output_never_holds_the_run`,
`removing_prunes_empty_groups`, `turning_off_removes_and_records`,
`turning_on_restores_after_confirmation`, `records_are_capped_and_set_aside`, `all_hooks_switch`,
`hook_limits_hold_at_n_and_n_plus_one`, `test_runs_ask_every_time`,
`test_runs_use_a_scratch_folder`, `test_runs_clean_the_environment`, `test_runs_stop_at_the_limit`,
`test_run_output_is_capped`, `outcomes_follow_exit_codes`, `decisions_are_parsed`,
`one_test_run_at_a_time`, `managed_and_off_hooks_do_not_run`, `samples_are_synthetic`,
`sample_must_parse_and_fit`, `test_run_output_is_masked`, `windows_runs_use_the_probed_shell`.

### P8-T07: Provenance and notices (lane D)

The sidecar's `config/resolve` through the library's merge, answering key paths only, within its
caps and time limit; the host's provenance call; `applies` and `changed`; the sessions a write
reaches; one notice per session through `AgentHost::post_notice`. **Tests:**
`resolve_answers_key_paths_only`, `resolve_caps_hold`, `resolve_times_out`,
`resolve_errors_are_reported`, `registry_policy_is_read_on_windows`, `env_model_is_answered`,
`provenance_goes_through_the_sidecar`, `provenance_needs_an_absolute_folder`, `changed_categories`,
`applies_follows_the_probe`, `sessions_reached_by_level_and_folder`, `other_agents_get_no_notice`,
`one_notice_per_session_per_write`, `notice_text_says_restart_or_now`,
`post_notice_reaches_history_and_webview`.

### P8-T08: The configuration view (lane E)

The lazy `ConfigView`: the folder selector, the three tabs, levels highest first with their
read-only
reasons, the Settings tab's effective rows and overridden values, Other keys masked, the Hooks tab's
list, the Files tab's groups and shadow marks, opening a file in the editor, the status line,
Refresh and the stamp poll while visible, the fallback line and the other agents line. **Tests:**
`activity_item_opens_the_view`, `folder_selector_lists_everywhere_and_known_folders`,
`levels_show_highest_first`, `read_only_levels_say_why`,
`settings_tab_shows_winners_and_overridden`, `other_keys_are_listed_masked`,
`hooks_tab_lists_by_event`, `files_tab_groups_and_shadow_marks`,
`selecting_a_file_opens_the_editor`, `status_line_and_refresh`, `stamp_poll_only_while_visible`,
`provenance_fallback_is_said`, `other_agents_line`, `config_text_is_inert`, `config_view_is_lazy`,
`masked_and_bypass_values_show_their_lines`.

### P8-T09: Forms and the review dialog (lane E, after P8-T08)

The lazy `ConfigForms` (permissions, default mode, extra folders, environment, model, status line,
output style) checking the Limits before sending edits; the lazy `ConfigDiff` review dialog with the
diff, problems, commands and reach; new, delete, backups and restore through it. **Tests:**
`permission_lists_edit_and_reorder`, `masked_rules_move_and_go`, `default_mode_never_offers_bypass`,
`forms_never_send_a_mask`,
`extra_folders_through_the_dialog`, `env_rows_hide_secret_values`, `replace_value_is_write_only`,
`model_and_status_line_forms`, `output_style_offers_found_and_built_in`,
`forms_check_limits_before_sending`, `review_dialog_shows_diff_problems_and_reach`,
`problems_disable_save`, `save_reports_conflict_and_cancel`, `new_and_delete_go_through_review`,
`backups_list_and_restore`, `new_files_open_after_creation`, `forms_and_review_are_lazy`.

### P8-T10: Hooks panel and test-runs (lane F, after P8-T09)

The lazy `HookEditor`: the hook form by event, its checks, the switch, the all-hooks switch per
level, remove through review, the test-run panel with the sample, the run and its result.
**Tests:** `hook_form_fields_by_event`, `hook_form_checks_limits`,
`editing_fixes_event_and_matcher`,
`hidden_commands_are_kept`, `run_panel_says_it_is_not_a_sandbox`,
`switch_turns_a_hook_off_and_on`, `all_hooks_switch_per_level`, `remove_goes_through_review`,
`test_run_panel_shows_sample`, `sample_must_parse`, `run_shows_outcome_and_outputs`,
`cancelled_run_shows_nothing`, `managed_hooks_cannot_run`, `hook_commands_are_code_text`,
`hook_editor_is_lazy`.

### P8-T11: Config files in the editor and restart (lane F)

`Config` tabs in edit mode with the review before save, problems, a cancelled review, read-only
reasons; "Restart session" in the session
menu, disabled during a turn, resuming by id in the same tab. **Tests:**
`config_files_open_in_edit_mode`, `config_save_reviews_first`, `problems_stop_the_save`,
`cancel_in_the_review_keeps_the_text`, `ordinary_files_save_as_before`, `read_only_reasons_show`,
`restart_session_in_the_menu`,
`restart_is_disabled_during_a_turn`, `restart_resumes_by_id_in_the_same_tab`,
`editor_loads_no_config_chunk_for_ordinary_files`.

### P8-T12: Verification and 0.11.0 (after the lanes)

- [ ] Gates on merged `main`; the cross-lane tests
  (`editor_save_of_a_config_file_is_backed_up_and_announced`,
  `file_tree_save_of_a_config_file_is_checked_end_to_end`, `hook_off_and_on_end_to_end`,
  `overview_uses_the_agent_s_order`,
  `overview_lists_hooks_and_off_records`, `hook_rows_name_their_file`); bundle and binary tables against
  the release Plan 8 started from.
- [ ] Demo scenes for the three tabs, a form, the review dialog with a command to confirm, a
  test-run result, a config file in the editor and a restart notice; headless checks at three sizes
  in both themes; no new chunk at start; no request outside the app, on load and while interacting;
  findings fixed in one wave.
- [ ] `docs/verification/plan-8.md`; P2-T16 manual checks; `CONTEXT.md`, architecture, README.
- [ ] Changelog; version 0.11.0; push, tag `v0.11.0`, release workflow, tap, bucket, README links.

## Deferred

Plan 8b (`P8-T13`, planned): other agents' configuration files; items that plugins bring; a skill's
other files; imports inside instruction files; rules folders if the probe finds them unread;
moving secret-looking environment values into a connection profile; announcing changes made outside
Peroun; test-running a hook with a real session's last input.
