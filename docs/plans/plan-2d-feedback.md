# Feedback pass Implementation Plan (Plan 2d)

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development to
> implement this plan task by task, with the blind-test protocol. Each task's status and its full
> detail live in `docs/tasks/<id>-<slug>.md`; this plan carries the rules shared by all of them.

**Goal:** Answer the user's feedback on 0.4.0 (values at session open, exact values, streaming,
drag between splits, a context bar, tidier sidebar groups) and release 0.4.2.

**Architecture:** Sidecar additions in `sidecar/src/claude/` (open-time values from a local
settings read, merged per-block assistant messages, coalesced text and thinking deltas, context
usage from the agent's own usage data); chat reducer and composer changes in `app/ui/src/chat/`; a
mouse-driven tab drag in `app/ui/src/workspace/`; sidebar group rules in `app/ui/src/`. No new
Tauri plugin, no new window setting.

**Tech stack:** as before. `remark-gfm` gives way to its two parse-only parts,
`micromark-extension-gfm` and `mdast-util-gfm` (MIT, already in the tree), to free bundle room.

**Spec:** `docs/specs/2026-12-24-feedback-pass.md`

User feedback from 2026-12-24 and the agreed directions, binding for every task:

| Task | What the user asked | Agreed direction |
| --- | --- | --- |
| P2-T38 | Show model and effort before the first message, changeable | Mode, model and effort pills with real values when the session opens; "Use my agent settings" reads the default mode from the user's settings file |
| P2-T39 | No "Default" labels; show the exact value | Pills show the effective value (for example "Medium", the real model name); "default" only in the tooltip; the same everywhere in the app |
| P2-T40 | Keep streaming | Find why text appears only when a message is complete, then restore live text and stream thinking |
| P2-T41 | Drag and drop sessions across splits | Drag tabs between panes and within a pane, drop markers, drop on an edge to split; keyboard alternative stays |
| P2-T42 | Token and context window bar | A slim bar under the composer: share of the context window used, tokens in the tooltip, gold near the limit; from usage data the agent already sends, no extra requests |
| P2-T43 | Groups collapsed by default, configurable | Setting "Collapse repository groups by default", on; an opened group stays open |
| P2-T44 | "Hidden repositories" looks like information | A one-line hint when nothing is hidden; the list only when something is |
| P2-T45 | "(NO FOLDER)" group is strange | "Other sessions" group last and collapsed; sessions with no messages hidden from the list, still searchable |

## Global Constraints

- In-app and public text names no brand or product: no agent, provider or model family names in
  Peroun's own strings. Model names the agent reports are data and show as reported. Tests use
  synthetic names ("Big 1", "model-test-2").
- Initial JS ≤ 170 KiB gzip -9, CSS ≤ 20 KiB gzip -9 (bundle budget gate). Before P2-T41's trim the
  initial JS is 167.0 KiB; after it about 160.3 KiB.
- No network calls or telemetry from Peroun. Listing models, commands, settings or usage costs no
  tokens and adds no request: allowed open-time reads are `supportedModels()`,
  `supportedCommands()`, `getSettings()` and the SDK's local `resolveSettings()`. Never call
  `getContextUsage()`.
- `bypassPermissions` is never offered or sent; Auto stays the default mode for new sessions.
- Light and dark follow the OS; text at AA (4.5:1), meaningful graphics at 3:1, in both themes;
  colour is never the only signal; every control has an accessible name and works from the keyboard
  with visible focus; animation only when `prefers-reduced-motion` is not `reduce`.
- `app/ui/src/App.css` is not edited in Plan 2d. New styles go into the new CSS file the task names,
  imported by its component, using only existing `var(--…)` tokens (no hex colours, no new tokens).
- Existing roles and accessible names stay unless a task says otherwise.
- No dependency changes except P2-T41's swap of `remark-gfm` for `micromark-extension-gfm` 3.0.0 and
  `mdast-util-gfm` 3.1.0.
- Synthetic test data only; never content from real agent session files.
- Each feature task adds one changelog fragment in `changelog.d/` with the name its task file gives.
- Commits: `test(<id>): …` from the test author, then `feat(<id>): …`; signed off (`-s`) with the
  trailer `Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>`; identity MrArnon
  `<max.polyakov.vrn@gmail.com>` only. Never `git stash`, never amend, never `--no-verify`, always
  explicit pathspecs. No organisation-specific names anywhere.
- Comments say why, briefly; no task ids in code or comments.

## Review Focus

1. One reply that thinks, writes, calls a tool and writes again (four per-block messages with one
   id): every block stays, in order, and nothing shown earlier disappears (P2-T40,
   `four_block_reply_keeps_every_block_in_order`).
2. A subagent streams while the main reply streams: none of its text lands in the main reply
   (P2-T40, `subagent_stream_events_stay_out_of_the_reply`).
3. A tab dropped on its own place, or on an edge of the pane it is alone in: nothing changes and no
   empty pane is left (P2-T41, `drop_on_own_place_or_own_edge_changes_nothing`).
4. The agent's settings file is missing, malformed, or the read hangs: the session opens at once and
   the pills fill in from the agent's report (P2-T38,
   `settings_read_failure_or_hang_never_delays_the_session`).
5. Compaction or a model with a different window mid-session: the bar follows the newest numbers
   and never keeps a stale window (P2-T42, `bar_follows_compaction_and_model_change`).

## Lanes

The tasks run in parallel worktrees, one per lane. No two lanes edit the same file; tasks within a
lane run in the order listed, and each task's `depends_on` records that order.

| Lane | Tasks, in order | Files the lane owns |
| --- | --- | --- |
| A — agent and chat | P2-T40 → P2-T38 → P2-T39 → P2-T42 | `sidecar/src/protocol.ts`; `sidecar/src/claude/map.ts`, `backend.ts`, new `deltas.ts`, new `settings.ts`; `app/ui/src/agent-types.ts`; `app/ui/src/chat/reducer.ts`, `sessionStore.ts`, `Composer.tsx`, `ChatView.tsx`, `MessageList.tsx`, new `preview.ts`, new `values.ts`, new `ContextBar.tsx`, new `stream.css`, new `context-bar.css`; `app/ui/src/workspace/NewSessionDialog.tsx`; `app/ui/src/profiles/ProfilesPanel.tsx`, `ProfileForm.tsx`; `app/src-tauri/src/commands.rs`, `lib.rs`, `agent/commands.rs`, `agent/mod.rs`; tests: `sidecar/tests/**`, `app/ui/tests/{chat,chat-look,models,profiles}/**`, new `app/ui/tests/{streaming,pills,wording,context-bar}/**`, `app/src-tauri/tests/e2e_agent.rs`, new `app/src-tauri/tests/agent_not_found.rs` |
| B — panes and tabs | P2-T41 | `app/ui/src/workspace/store.ts`, `Pane.tsx`, `TabStrip.tsx`, `Workspace.tsx`, new `tabDrag.ts`, new `tab-drag.css`; `app/ui/src/MarkdownText.tsx`, new `app/ui/src/markdownGfm.ts`; `app/ui/package.json`, `package-lock.json`, `THIRD_PARTY_NOTICES.md`; tests: `app/ui/tests/panes/**`, new `app/ui/tests/tab-drag/**`, new `app/ui/tests/markdown/**` |
| C — sidebar and settings | P2-T43 → P2-T44 → P2-T45 | `app/ui/src/SessionSidebar.tsx`, `grouping.ts`, `groupPrefs.ts`; `app/ui/src/workspace/SettingsView.tsx`; tests: `app/ui/tests/setup.ts`, `app/ui/tests/sidebar-groups/**`, `app/ui/tests/SessionSidebar.test.tsx`, `app/ui/tests/modes/workspace-modes.test.tsx`, new `app/ui/tests/settings/**` |
| — (after the lanes) | P2-T46 | `CHANGELOG.md`, `changelog.d/**` (removal), version files (`Cargo.toml` of the app and the five crates, `Cargo.lock`, `app/src-tauri/tauri.conf.json`, `app/ui/package.json`, `sidecar/package.json`, `package-lock.json`), `app/ui/src/demo/**` (synthetic model names), `docs/verification/plan-2d.md`, `docs/tasks/**` |

Each task also adds its own `changelog.d/<name>.<kind>.md`; the names differ, so they never clash.

Merge order:

1. Lane B (P2-T41) merges to `main` first: it frees the bundle room the other lanes use.
2. Lane C merges when done; its additions fit the budget without the trim.
3. Lane A rebases onto `main` after Lane B has merged, runs its final `cargo xtask check` there, and
   merges last of the lanes. If an earlier Lane A gate fails only on the bundle budget, it waits for
   Lane B rather than trimming on its own.
4. P2-T46 starts on `main` after all three lanes have merged.

Cross-lane facts that hold without shared files:

- Lane A keeps the mode pill's accessible name (`Mode: Manual (from your settings)`), so Lane C's
  edit of `workspace-modes.test.tsx` (the "Use my agent settings" option) never meets Lane A's work.
- Lane C's `tests/setup.ts` turns "Collapse repository groups by default" off for every suite, so
  the existing tests in other lanes' folders that click sidebar sessions keep passing; Lane C's own
  tests turn it on.
- Lane B changes no chat file and no event; Lane A changes no workspace file but
  `NewSessionDialog.tsx`.

---

### P2-T40: Streaming replies (Lane A, first)

**Files:** `sidecar/src/claude/map.ts`, `backend.ts`, new `deltas.ts`, `sidecar/src/protocol.ts`,
`app/ui/src/agent-types.ts`, `app/ui/src/chat/reducer.ts`, `MessageList.tsx`, new `preview.ts`,
new `stream.css`; Tests: `sidecar/tests/stream-merge.test.ts`, `sidecar/tests/stream-deltas.test.ts`,
`app/ui/tests/streaming/*.test.tsx`, one ignored probe in `app/src-tauri/tests/e2e_agent.rs`.

**Behaviour:** per-block assistant messages of one id are merged in the sidecar; deltas carry their
block index; thinking deltas stream; subagent stream events stay out; deltas are coalesced every
50 ms; the reducer takes a later block's delta after a finished block; a collapsed thinking
disclosure shows a live one-line preview.

**Tests:** `four_block_reply_keeps_every_block_in_order`, `per_block_messages_merge_by_id`,
`repeated_message_is_not_duplicated`, `thinking_deltas_are_mapped`,
`subagent_stream_events_stay_out_of_the_reply`, `deltas_coalesce_within_50ms`,
`pending_delta_flushes_before_any_other_event`, `later_block_delta_after_a_finished_block_streams`,
`late_delta_for_a_finished_block_is_ignored`, `new_block_starts_a_new_paragraph`,
`thinking_preview_while_streaming`, e2e `replies_stream_before_they_complete`.

### P2-T38: Model and effort before the first message (Lane A, second)

**Files:** new `sidecar/src/claude/settings.ts`, `backend.ts`, `protocol.ts`, `agent-types.ts`,
`app/ui/src/chat/reducer.ts`, `Composer.tsx`; Tests: `sidecar/tests/agent-settings.test.ts`,
`sidecar/tests/defaults-at-open.test.ts`, `app/ui/tests/pills/at-open.test.tsx`, one ignored probe in
`e2e_agent.rs`.

**Behaviour:** the requested mode shows at once; with "Use my agent settings" a `settingsMode` event
reports the settings files' mode; the model and effort guesses follow the spec's precedence until the
agent reports; all reads are local, bounded and non-blocking.

**Tests:** `settings_mode_sent_when_no_mode_requested`, `no_settings_mode_when_a_mode_is_requested`,
`current_model_known_before_the_first_prompt`, `effort_known_before_the_first_prompt`,
`effort_clamped_to_the_model_levels`, `agent_report_replaces_the_guess`,
`settings_read_failure_or_hang_never_delays_the_session`, `bypass_from_settings_is_shown_not_sent`,
`pills_show_at_open_and_change_before_the_first_prompt`; e2e `values_known_before_first_prompt`.

### P2-T39: Exact values instead of Default (Lane A, third)

**Files:** new `app/ui/src/chat/values.ts`, `Composer.tsx`, `sidecar/src/claude/backend.ts`,
`protocol.ts`, `agent-types.ts`, `NewSessionDialog.tsx`, `ProfilesPanel.tsx`, `ProfileForm.tsx`,
`app/src-tauri/src/commands.rs`, `lib.rs`, `agent/commands.rs`, `agent/mod.rs`; Tests:
`app/ui/tests/pills/exact-values.test.tsx`, `app/ui/tests/wording/*.test.tsx`,
`sidecar/tests/version-wording.test.ts`, `app/src-tauri/tests/agent_not_found.rs`, plus the
existing tests the task file lists.

**Behaviour:** pills show the effective value; the default row shows its real model's name;
"default" and "from your agent settings" only in tooltips, descriptions and menu notes; unknown
values say "not reported"; product names leave in-app text.

**Tests:** `default_row_shows_the_model_it_resolves_to`, `effort_pill_shows_the_level`,
`unknown_values_say_not_reported`, `mode_pill_shows_only_the_mode`,
`menu_names_the_default_row_by_its_model`, `ui_text_names_no_product`,
`version_errors_name_no_product`, Rust `agent_not_found_names_no_product`.

### P2-T42: Token and context window bar (Lane A, fourth)

**Files:** `sidecar/src/claude/map.ts`, `backend.ts`, `protocol.ts`, `agent-types.ts`, `reducer.ts`,
`sessionStore.ts`, `ChatView.tsx`, `Composer.tsx`, new `ContextBar.tsx`, new `context-bar.css`;
Tests: `sidecar/tests/context-usage.test.ts`, `app/ui/tests/context-bar/*.test.tsx`.

**Behaviour:** a `contextUsage` event from the latest main-loop usage and the result's window; a
3 px `meter` under the composer once both are known; tooltip with tokens; gold with a visible
percentage and icon at 80 % or more.

**Tests:** `usage_from_the_main_loop_message`, `window_from_the_current_model`,
`bar_follows_compaction_and_model_change`, `bar_hidden_until_window_known`,
`meter_value_and_tooltip`, `gold_and_visible_percentage_near_the_limit`,
`fill_contrast_in_both_themes`, `restart_starts_without_old_usage`.

### P2-T41: Drag sessions across splits (Lane B)

**Files:** `app/ui/src/workspace/store.ts`, `Pane.tsx`, `TabStrip.tsx`, `Workspace.tsx`, new
`tabDrag.ts`, new `tab-drag.css`, `app/ui/src/MarkdownText.tsx`, new `markdownGfm.ts`,
`app/ui/package.json`, `package-lock.json`, `THIRD_PARTY_NOTICES.md`; Tests:
`app/ui/tests/tab-drag/*.test.ts(x)`, `app/ui/tests/markdown/gfm-parse.test.tsx`.

**Behaviour:** first the GFM trim; then `moveTab` and `splitWithTab` actions, a pure `dropTarget`
geometry, a 4 px mouse drag with markers, Escape to cancel, Alt+Shift+Left/Right on a focused tab,
announcements in a polite live region.

**Tests:** `gfm_still_renders_tables_strikethrough_tasks_and_autolinks`,
`no_stringify_half_in_dependencies`, `move_tab_within_and_across_panes`,
`split_with_tab_on_either_side`, `drop_on_own_place_or_own_edge_changes_nothing`,
`drop_target_geometry`, `drag_shows_markers_and_drops`, `escape_or_outside_cancels`,
`click_without_drag_still_activates`, `keyboard_moves_tab_and_announces`.

### P2-T43: Groups collapsed by default (Lane C, first)

**Files:** `app/ui/src/groupPrefs.ts`, `SessionSidebar.tsx`, `SettingsView.tsx`,
`app/ui/tests/setup.ts`; Tests: `app/ui/tests/sidebar-groups/collapse-default.test.tsx`.

**Behaviour:** the setting (on by default) decides a group's start state; opened groups are
remembered in `peroun.expandedGroups`; with it off, 0.4.0's `peroun.collapsedGroups` rule holds.

**Tests:** `groups_start_collapsed`, `opened_group_stays_open_across_reloads`,
`setting_off_restores_open_groups`, `setting_persists_and_applies_at_once`,
`search_shows_all_groups_open`.

### P2-T44: Hidden repositories hint (Lane C, second)

**Files:** `app/ui/src/workspace/SettingsView.tsx`; Tests:
`app/ui/tests/settings/hidden-hint.test.tsx`, plus the existing tests the task file lists.

**Behaviour:** one hint line when nothing is hidden, heading and list otherwise; the default-mode
wording names no product.

**Tests:** `hint_line_when_nothing_is_hidden`, `heading_and_list_when_something_is_hidden`,
`default_mode_wording_names_no_product`.

### P2-T45: Other sessions group (Lane C, third)

**Files:** `app/ui/src/grouping.ts`, `SessionSidebar.tsx`, `groupPrefs.ts`, `SettingsView.tsx`;
Tests: `app/ui/tests/sidebar-groups/other-sessions.test.tsx`, plus the existing test the task file
lists.

**Behaviour:** sessions without a folder group as "Other sessions", always last, collapsed until
opened, without a hide menu; sessions with no user message are left out of the list, not of search.

**Tests:** `no_folder_sessions_group_last_as_other_sessions`, `other_sessions_starts_collapsed`,
`other_sessions_has_no_hide_menu`, `empty_sessions_left_out_of_the_list`,
`search_still_finds_empty_sessions`, `folder_named_like_the_group_stays_separate`.

### P2-T46: Verification and 0.4.2 (after the lanes)

- [ ] Gates on merged `main`: `cargo xtask check`, `cargo xtask linux`, `cargo xtask windows-check`.
- [ ] End-to-end probes: the fake-gateway set (including `no_model_request_before_first_prompt` and
  `values_known_before_first_prompt`) and `replies_stream_before_they_complete`.
- [ ] The product-name sweep and the bundle numbers recorded.
- [ ] `docs/verification/plan-2d.md`; manual checks added to P2-T16; changelog assembled; version
  0.4.2. No screenshots or browser use in this release.

## Note for Plan 3

Plugins, marketplaces and MCP follow the layout of the panels in the comparable editor extension
(a list with status, switch and actions; details; an add form), with Peroun's own code and look.
