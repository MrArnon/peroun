# Usability pass Implementation Plan (Plan 2c)

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development to
> implement this plan task by task, with the blind-test protocol. Each task's status lives in
> `docs/tasks/<id>-<slug>.md`.

**Goal:** Fix the rough edges found in 0.3.0 daily use and give the brand one identity, released as
0.4.0.

**Architecture:** UI changes in `app/ui`, small sidecar additions (commands and models from the
agent at session start), one Tauri plugin (dialog) and capability, VS Code-like diff colours, and
file links through `tauri-plugin-opener`.

**Tech stack:** as before; adds `tauri-plugin-dialog` (and `tauri-plugin-opener` if not yet
present), both official, MIT OR Apache-2.0.

**Spec:** `docs/specs/2026-12-23-usability-pass.md`

## Global Constraints

- Licenses on the allowlist only; no network calls or telemetry; agent text renders inertly;
  synthetic test data only; secrets only in the OS keychain.
- Initial JS ≤ 170 KB gzip, CSS ≤ 20 KB gzip (bundle budget gate).
- `bypassPermissions` is never offered or sent.
- Listing commands or models must not cause a model request.
- Light and dark themes in every new surface; AA contrast; colour never the only signal.
- Existing roles and accessible names stay, except the header "Permission mode" select and the
  status bar mode, which this plan removes (their tests move to the composer pill).
- Never use `git stash`; commit with explicit pathspecs; never amend.

## Review Focus

1. Auto unavailable (managed policy or model) → the session still starts, in the settings mode,
   and the pill says why (P2-T28).
2. A folder chosen in the dialog that is a symlink, has spaces or non-ASCII characters → selected
   and started correctly (P2-T27).
3. The agent pushes a new command list mid-session → suggestions replace, not append (P2-T30).
4. A Markdown path such as `../outside.txt` or `/etc/hosts` → not linked (P2-T33).
5. A Failed session past the removal time → still listed until seen (P2-T32).

---

### P2-T27: Folders in New session

**Files:** `app/ui/src/workspace/NewSessionDialog.tsx`, `app/ui/src/api.ts`,
`app/src-tauri/src/commands.rs` (known repositories filter), `app/src-tauri/Cargo.toml`,
`app/src-tauri/src/lib.rs`, `app/src-tauri/capabilities/default.json`; Tests:
`app/ui/tests/folders/*.test.tsx`, `app/src-tauri/tests/known_repos.rs`.

**Behaviour:** the repository list drops missing folders and temporary ones (system temp dir and
below, `/tmp`, `/private/tmp`, `/private/var/folders`); "Choose folder…" opens the native dialog;
the result is selected and added to the recent list; cancel changes nothing.

**Tests:** `drops_missing_and_temporary_folders`, `keeps_recent_order`, `choose_folder_selects_result`,
`cancelled_dialog_changes_nothing`, `chosen_folder_joins_recent`, `dialog_capability_granted`.

### P2-T28: Modes

**Files:** `app/ui/src/chat/Composer.tsx` (mode menu), `app/ui/src/chat/ChatView.tsx` (remove the
header select), `app/ui/src/StatusBar.tsx` (remove the mode), `app/ui/src/workspace/SettingsView.tsx`,
`sidecar/src/claude/backend.ts` (start mode, availability); Tests: `app/ui/tests/modes/*.test.tsx`,
`sidecar/tests/modes.test.ts`, plus the older tests that used the header select, moved to the pill.

**Behaviour:** menu Auto, Plan, Accept edits, Manual, More → Don't ask; never bypass. New and resumed
sessions start in Settings → Sessions → "Default mode for new sessions" (Auto by default, stored in
localStorage `peroun.defaultMode`). When the agent reports Auto unavailable, start in the settings
mode and show the reason on the pill. The pill shows the agent-reported mode with "(from your
settings)" when it came from settings.

**Tests:** `menu_lists_real_modes_without_bypass`, `new_session_starts_in_default_mode`,
`resume_starts_in_default_mode`, `auto_unavailable_falls_back_and_explains`,
`pill_shows_reported_mode`, `header_and_status_bar_have_no_mode`, sidecar
`start_mode_passed_to_agent`, `bypass_never_sent`.

### P2-T29: Models

**Files:** `sidecar/src/claude/backend.ts`, `sidecar/src/protocol.ts`, `app/ui/src/agent-types.ts`,
`app/ui/src/chat/Composer.tsx` (model and effort pickers), `app/ui/src/profiles/ProfileForm.tsx`,
`app/src-tauri/src/profiles.rs`; Tests: `app/ui/tests/models/*.test.tsx`,
`sidecar/tests/models.test.ts`, `app/src-tauri/tests/profiles_models.rs`.

**Behaviour:** at session start the sidecar sends the agent's models (value, display name,
description, effort levels) and the current model as a `models` event; the composer picker lists
them, marks the current one and changes it with the agent's set-model call; an effort picker shows
only for models with effort levels. Profiles have one `defaultModel` (or none = provider's
default); the Opus/Sonnet/Haiku mapping moves to a collapsed Advanced group, shown for gateway
connections. Saved 0.3.0 profiles keep their tier values.

**Tests:** `models_event_lists_agent_models`, `picker_marks_current_and_sets_model`,
`effort_picker_only_when_supported`, `profile_default_model_round_trip`,
`advanced_tiers_only_for_gateway`, `old_profiles_keep_tiers`.

### P2-T30: Slash commands from the start

**Files:** `sidecar/src/claude/backend.ts`, `sidecar/src/claude/map.ts`, `app/ui/src/chat/reducer.ts`,
`app/ui/src/chat/Composer.tsx`; Tests: `sidecar/tests/commands.test.ts`,
`app/ui/tests/commands/*.test.tsx`, an e2e check in `app/src-tauri/tests/e2e_agent.rs`.

**Behaviour:** on session open the sidecar asks the agent for its commands and sends a `commands`
event (name, description, argument hint); a later push replaces the list. Suggestions show
description and hint. The e2e probe asserts that no API request reaches the gateway before the
first prompt.

**Tests:** `commands_sent_on_open`, `pushed_list_replaces`, `suggestions_show_description_and_hint`,
`suggestions_before_first_prompt`; e2e `no_model_request_before_first_prompt`.

### P2-T37: A git repository for every working folder

**Files:** `crates/peroun-git/src/lib.rs` (`ensure_repo`), `app/src-tauri/src/agent/commands.rs` (call
before start), `app/ui/src/workspace/SettingsView.tsx`, `app/ui/src/api.ts`; Tests:
`crates/peroun-git/tests/ensure_repo.rs`, `app/ui/tests/git-init/*.test.tsx`.

**Interfaces:** `peroun_git::ensure_repo(dir: &Path, refused: &[PathBuf]) -> EnsureRepo` with
`enum EnsureRepo { Existing, Created, Skipped(String) }` — `Existing` when `dir` is inside a work
tree, `Created` after `git init`, `Skipped(reason)` for refused folders (home, a filesystem root, the
temp roots, missing folders) or when git is missing or fails. The start request carries
`initGit: bool` (localStorage `peroun.initGit`, default true).

**Behaviour:** as in the spec; the UI shows the notice "Created a git repository in <folder>" in
the chat when the agent reports `Created`, and a quiet notice with the reason for `Skipped`.

**Tests:** `existing_repo_left_alone`, `plain_folder_initialised_without_commit`,
`subfolder_of_repo_is_existing`, `home_root_and_temp_refused`, `missing_git_is_skipped`; UI
`setting_on_by_default_and_persists`, `start_sends_init_flag`, `created_notice_shown`.

### P2-T31: Sidebar groups

**Files:** `app/ui/src/SessionSidebar.tsx`, `app/ui/src/workspace/SettingsView.tsx`; Tests:
`app/ui/tests/sidebar-groups/*.test.tsx`.

**Behaviour:** a disclosure button per repository group, state remembered
(`peroun.collapsedGroups`); a group menu with "Hide this repository"; Settings → Sessions lists
hidden repositories with "Show" (`peroun.hiddenGroups`); search still finds hidden sessions and
marks them "Hidden".

**Tests:** `group_collapses_and_remembers`, `hide_and_show_repository`,
`search_finds_hidden_sessions_marked`.

### P2-T32: Live sessions

**Files:** `app/ui/src/workspace/LiveSessions.tsx`, `app/ui/src/workspace/store.ts`,
`app/ui/src/workspace/SettingsView.tsx`, `app/ui/src/App.css`; Tests: `app/ui/tests/live/*.test.tsx`.

**Behaviour:** the remove button is a 16 px icon button named "Remove from Live" with a tooltip,
always visible (the title truncates); closed sessions leave Live after the chosen time (15 min,
60 min default, 4 h, never; `peroun.liveRemoval`); a Failed session stays until seen; "Clear closed"
on the Live heading; running and idle sessions are never removed.

**Tests:** `remove_button_named_and_visible`, `closed_removed_after_60_minutes`,
`failed_stays_until_seen`, `clear_closed_removes_only_closed`, `removal_setting_persists`,
`running_never_removed`.

### P2-T33: File links

**Files:** `app/ui/src/chat/links.ts`, `app/ui/src/chat/ToolCard.tsx`, `app/ui/src/chat/DiffView.tsx`,
`app/ui/src/MarkdownText.tsx`, `app/src-tauri/src/commands.rs` (resolve and open a path inside the
session folder), capabilities; Tests: `app/ui/tests/links/*.test.tsx`,
`app/src-tauri/tests/open_path.rs`.

**Behaviour:** paths in tool rows, diff headers and Markdown that resolve inside the session folder
and exist become links; `path:line` keeps the line for later; click opens with the default app; a
secondary action reveals in Finder or Explorer. The Rust command refuses paths outside the session
folder after resolving symlinks and `..`.

**Tests:** `tool_row_path_is_link`, `markdown_path_inside_folder_is_link`,
`outside_and_missing_paths_not_linked`, `path_line_parsed`, Rust `open_refuses_outside_folder`,
`open_resolves_symlinks_before_check`.

### P2-T36: Diff colours

**Files:** `app/ui/src/chat/DiffView.tsx`, `app/ui/src/chat/wordDiff.ts`, `app/ui/src/App.css`;
Tests: `app/ui/tests/diff/*.test.tsx`.

**Behaviour:** added and removed lines on green and red tints, changed words within a changed line
on a stronger tint (a small in-house word diff, no dependency), a gutter bar per changed line;
`--add-*` and `--del-*` pairs plus word pairs at AA in both themes; the component takes old and new
text so the code viewer can reuse it.

**Tests:** `added_and_removed_lines_marked`, `changed_words_marked_within_line`,
`unchanged_lines_unmarked`, `diff_pairs_meet_aa`.

### P2-T34: Identity

**Files:** `app/ui/src/App.css` (colour roles), `app/ui/src/ui/icons.tsx` (brand mark),
`app/ui/src/workspace/EmptyState.tsx`, `brand/` (mark source SVG, icon sources), `app/src-tauri/icons/`;
Tests: `app/ui/tests/design/identity.test.ts`.

**Behaviour:** colour roles per the spec (storm indigo accent, lightning gold, oak green, fire red,
ash and stone neutrals) at AA in both themes; an original six-petal thunder rosette as the brand
mark in the empty state and the app icon sources; functional icons unchanged.

**Tests:** `roles_meet_aa_in_both_themes`, `brand_mark_renders_with_title`,
`empty_state_shows_brand_mark`.

### P2-T35: Verification and 0.4.0

- [ ] Gates: `cargo xtask check`, `cargo xtask linux`, `cargo xtask windows-check`.
- [ ] Demo states updated (modes, models, commands, groups, Live removal, links) and screenshots
  in light and dark at 1280×800 and 900×700, reviewed against the spec; findings fixed in one wave.
- [ ] End-to-end probe: no model request before the first prompt; Auto start and fallback.
- [ ] Debug bundle (`cargo tauri build --debug`): notifications and the badge show as Peroun,
  not the terminal.
- [ ] `docs/verification/plan-2c.md`; changelog fragments; version 0.4.0.
