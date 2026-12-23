# Design pass Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development to
> implement this plan task-by-task, with the blind-test protocol in CONTRIBUTING.md. Steps use
> checkbox (`- [ ]`) syntax for tracking. Each task's status lives in `docs/tasks/<id>-<slug>.md`.

**Goal:** Make Peroun pleasant for many people to use — a coherent light and dark look, a familiar
shell, a calm chat and keyboard-first operation — without becoming heavier or slower.

**Architecture:** CSS tokens and a small inline SVG icon module in `app/ui/src/ui/`; the workspace
splits into shell parts (`ActivityBar`, `Sidebar`, `Pane`, `TabStrip`, `EmptyState`) under
`app/ui/src/workspace/`; chat rendering changes stay inside `app/ui/src/chat/`; one Rust addition,
a native app menu that emits `menu-action` events. A new gate step enforces the bundle budget.

**Tech stack:** React 19, TypeScript, Vitest + Testing Library, plain CSS custom properties, Tauri 2
menu API, `cargo xtask`.

**Spec:** `docs/specs/2026-12-22-design-pass.md` (approved 2026-12-22, with one change: the
activity bar has no Profiles item; profiles live in Settings, see ruling D1).

## Global Constraints

- Everything in Plan 1 and Plan 2 Global Constraints still applies (licenses, no network, inert
  agent text, synthetic test data, no task ids in code, minimal comments).
- Budgets: initial JavaScript ≤ 170 KB gzipped, CSS ≤ 20 KB gzipped, the terminal a lazy chunk; no
  new runtime dependencies; no web fonts, icon fonts or remote images.
- Every colour comes from theme tokens; light and dark both meet WCAG AA; status never relies on
  colour alone.
- Motion: 120 ms opacity/height transitions only, none under `prefers-reduced-motion`.
- Every role and accessible name already asserted by an existing test keeps working; new names are
  added beside them.
- No product logos, names, brand colours or icon artwork from VS Code or the Claude Desktop app.

## Rulings made while planning

- **D1.** The user does not need Profiles day to day. The activity bar has Sessions and Settings
  only; Settings holds Appearance (the theme switch) and Connections (the existing profiles panel).
  The profile pill in the chat header and composer is hidden while the profile is the default.
- **D3.** At the user's request (2026-12-22), the theme switch leaves the status bar and lives
  only in Settings → Appearance.
- **D2.** The design pass ships as task ids `P2-T19`…`P2-T24` in this plan (version 0.3.0) so the
  later plans keep their numbers.

## Review Focus

1. A very long session (thousands of items) while streaming → no dropped frames from re-rendering
   the whole list; grouping must not recompute over the full list per delta (P2-T22).
2. A narrow window (≤ 900 px) with two panes → no horizontal page scroll, the chat column shrinks,
   tab titles truncate with an ellipsis (P2-T21, P2-T22).
3. Keyboard only: every action in the shell, cards and dialogs reachable, visible focus everywhere
   (P2-T20, P2-T23).
4. Saved layouts from 0.2.0 → load without error (P2-T21).
5. Switching theme while a terminal and a dialog are open → both update live (P2-T19).

---

### P2-T19: Foundations and the bundle budget

**Files:** `app/ui/src/App.css` (tokens), `app/ui/src/ui/icons.tsx`, `xtask/src/budget.rs`,
`xtask/src/check.rs`; Tests: `app/ui/tests/design/foundations.test.ts`,
`app/ui/tests/design/icons.test.tsx`, `xtask/tests/budget.rs`.

**Interfaces (Produces):**

- CSS tokens on `:root` and `:root[data-theme="dark"]`: `--space-1`…`--space-6` (4, 8, 12, 16,
  24, 32 px), `--radius-control` 4px, `--radius-card` 8px, `--radius-pill` 999px, `--text-caption`
  11px, `--text-small` 12px, `--text-ui` 13px, `--text-body` 14px, `--text-title` 16px,
  `--text-display` 20px, `--font-ui` (system UI stack), `--font-mono` (system mono stack); colour
  pairs `--surface-1-fg/-bg`, `--surface-2-fg/-bg`, `--overlay-fg/-bg`, `--accent-fg/-bg`,
  `--ok-fg/-bg`, `--warn-fg/-bg`, `--danger-fg/-bg`, `--info-fg/-bg`, `--add-fg/-bg`,
  `--del-fg/-bg`, plus `--focus` (hex) — all hex, as the existing token tests require.
- `icons.tsx` exports `Icon({ name, title? })` and `type IconName` = `"sessions" | "settings" |
  "chat" | "terminal" | "transcript" | "close" | "split" | "plus" | "search" | "send" | "stop" |
  "check" | "error" | "spinner" | "file" | "folder" | "branch" | "chevron-right" | "chevron-down" |
  "warning" | "info" | "dot"` (22 icons): an inline `<svg>` 16×16, `viewBox="0 0 16 16"`,
  `stroke="currentColor"`, `fill="none"`, `aria-hidden="true"` unless `title` is given (then
  `role="img"` and a `<title>`).
- `xtask::budget::{Chunk, measure(dist: &Path) -> Result<Vec<Chunk>, String>,
  check(chunks: &[Chunk], js_kb: u32, css_kb: u32) -> Result<(), String>}`; `Chunk { path:
  String, gzip_bytes: u64, initial: bool }`; initial = referenced by a `<script src>` or
  `<link rel="stylesheet">` in `dist/index.html`. Gate step "bundle budget" runs `vite build` into
  `target/ui-dist` and checks 170 / 20 KB; the error names each chunk over budget.

**Behaviour:** Body text, controls and chat use the type and spacing tokens; no literal pixel font
sizes outside the token blocks. `prefers-reduced-motion: reduce` sets every transition to none.

**Tests:** foundations — `spacing_and_type_tokens_defined`, `all_pairs_meet_aa_in_both_themes`
(extends to the new pairs), `no_literal_font_sizes_outside_tokens`,
`reduced_motion_disables_transitions`; icons — `every_icon_renders_svg_current_color`,
`icon_decorative_by_default_and_titled_when_named`; budget — `measure_marks_initial_chunks`,
`check_names_chunk_over_budget`, `lazy_chunks_not_counted`.

### P2-T20: Shell — activity bar, sidebar, settings, status bar

**Files:** `app/ui/src/App.tsx`, `app/ui/src/workspace/{ActivityBar.tsx,Sidebar.tsx,
SettingsView.tsx}`, `app/ui/src/StatusBar.tsx`, `app/ui/src/App.css`; Tests:
`app/ui/tests/shell/*.test.tsx`.

**Interfaces:** `ActivityBar` renders `role="navigation"` named "Activity" with toggle buttons
"Sessions" and "Settings" (`aria-pressed`); selecting one shows its view in the sidebar; pressing
the active one collapses the sidebar. The sidebar is `role="complementary"` named by the view
title, has a separator `role="separator"` with `aria-orientation="vertical"` named "Resize
sidebar" (Arrow keys ±16 px, drag with the pointer), width clamped to 220–480 px and stored in
`localStorage` key `peroun.sidebarWidth` (guarded). Settings view: headings "Appearance" (contains
the existing ThemeSelect) and "Connections" (contains the existing profiles panel). Status bar:
`role="status"`-free footer `role="contentinfo"` showing the index text (existing), the focused
session's mode and — only when not the default — profile name. The status bar no longer hosts the
ThemeSelect (ruling D3).

**Behaviour:** The existing "Profiles" toggle button in the workspace goes away; the existing
profile and theme tests keep passing because their components are unchanged and still rendered
(inside Settings). The app header with the `<h1>` is replaced by the activity bar; the window keeps
its native title.

**Tests:** `activity_bar_switches_views`, `active_item_toggles_sidebar_collapse`,
`sidebar_resize_by_keyboard_and_clamped`, `sidebar_width_persists_and_survives_storage_errors`,
`settings_shows_appearance_and_connections`, `status_bar_hides_default_profile`,
`theme_switch_only_in_settings`.

### P2-T21: Panes, tabs and empty states

**Files:** `app/ui/src/workspace/{Workspace.tsx,Pane.tsx,TabStrip.tsx,EmptyState.tsx,store.ts}`,
`app/ui/src/App.css`; Tests: `app/ui/tests/panes/*.test.tsx`.

**Interfaces:** each tab is `role="tab"` (existing) with a leading icon by kind and, when it has
unseen activity, a dot with the accessible description "New activity". Transcripts open as normal
tabs (several allowed; opening an already open one focuses it). `EmptyState({ variant: "app" |
"pane" | "history" })`: "app" — heading "No sessions open", buttons "New session" and "Open a recent
session" (a list of the five most recent history rows); "pane" — heading "This pane is empty",
buttons "New session", "Move the current tab here" (enabled when another pane has an active tab);
"history" — heading "No sessions yet" with one line of help.

**Behaviour:** Split adds an empty pane after the focused one (max 4, existing). Closing a pane's
last tab closes the pane unless it is the only pane. Unseen: a chat tab gets the dot when a
`textDelta`, `assistantMessage`, request or `turnEnd` event arrives while it is not the active tab
of the focused pane; showing it clears the dot. Saved layouts from 0.2.0 load: unknown fields
ignored, missing tabs dropped, an unusable layout becomes one empty pane.

**Tests:** `transcripts_open_as_tabs_and_refocus`, `tab_icons_by_kind`, `unseen_dot_set_and_cleared`,
`last_tab_close_closes_pane_unless_only`, `empty_pane_actions`, `app_empty_state_lists_recent`,
`old_layout_loads`.

### P2-T22: Chat look

**Files:** `app/ui/src/chat/{MessageList.tsx,ToolCard.tsx,ToolGroup.tsx,group.ts,DiffView.tsx,
ChatView.tsx,*Card.tsx}`, `app/ui/src/App.css`; Tests: `app/ui/tests/chat-look/*.test.tsx`.

**Interfaces:** `group.ts` exports `groupItems(items: ChatItem[]): RenderRow[]` where `RenderRow`
= `{ kind: "item"; item: ChatItem } | { kind: "readGroup"; items: ToolItem[] }`; read-only tools
are `Read`, `Glob`, `Grep`, `LS`; a group forms from two or more consecutive read-only tool items;
pure and memoizable by input identity. A group row is a button named "Read <n> files" when all are
`Read`, else "<n> lookups"; `aria-expanded`; expanding lists each item's tool row. Tool rows show
the tool name and summary (existing names kept) with a status icon labelled "Running", "Done" or
"Failed". User messages render with `data-role="user"`, assistant with `data-role="assistant"`;
thinking is a collapsed disclosure button "Thinking".

**Behaviour:** The message column is centred with max width 760 px. Cards keep all existing
buttons and names; one button per card is primary (`data-variant="primary"`): Allow once,
Submit, Approve. The header shows the title, the repository's last segment and branch when known,
and the profile pill only when not the default.

**Tests:** `group_items_two_or_more_consecutive_reads`, `group_breaks_on_other_items`,
`group_is_stable_for_same_input` (same array → same rows identity per row), `read_group_names`,
`tool_row_status_labels`, `user_and_assistant_roles`, `thinking_collapsed_by_default`,
`primary_button_per_card`, `header_hides_default_profile`.

### P2-T23: Composer and keyboard

**Files:** `app/ui/src/chat/Composer.tsx`, `app/ui/src/keyboard.ts`, `app/src-tauri/src/menu.rs`,
`app/src-tauri/src/lib.rs`, `app/ui/src/App.css`; Tests: `app/ui/tests/keyboard/*.test.ts(x)`,
`app/src-tauri/tests/menu.rs`.

**Interfaces:** `keyboard.ts` exports `type Action = "newSession" | "focusSearch" | "split" |
"closeTab" | "focusPane1" | "focusPane2" | "focusPane3" | "focusPane4" | "toggleSidebar"` and
`actionFor(e: { key: string; metaKey: boolean; ctrlKey: boolean; shiftKey: boolean; altKey:
boolean }, platform: "mac" | "other"): Action | null` (⌘ on mac, Ctrl elsewhere; N, K, \\, W,
1–4, B; any other combination → null). Rust `menu::build(app) -> tauri::Result<Menu>` with items
whose ids equal the action names and accelerators `CmdOrCtrl+N` etc., plus the standard
Edit menu (cut, copy, paste, select all) and Quit; a menu click emits `menu-action` with the id.
The UI handles each action once whether it came from the menu or a keydown. Composer: the input
grows to 40 % of the pane; a mode pill button named "Mode: <mode>" opens a menu of default,
acceptEdits, plan (existing setMode call); the send button is named "Send" and becomes "Stop"
while running (calls interrupt; the existing "Interrupt" button keeps its name too or is the same
button named "Interrupt" — keep the existing test name by giving the Stop button the accessible
name "Interrupt").

**Behaviour:** Shortcuts work while typing in the composer; plain keys never trigger actions;
Esc closes the open popover or dialog. ⌘W closes the active tab (with the existing confirmation)
instead of the window.

**Tests:** keyboard — `mac_uses_meta_other_uses_ctrl`, `plain_keys_never_act`,
`all_actions_mapped`; composer — `mode_pill_menu_sets_mode`, `send_becomes_stop_while_running`,
`input_grows_with_content`; menu (Rust) — `menu_has_action_items_with_accelerators`.

### P2-T25: Attention signals

**Files:** `app/ui/src/workspace/attention.ts`, `app/ui/src/workspace/store.ts`,
`app/ui/src/workspace/TabStrip.tsx`, `app/ui/src/workspace/LiveSessions.tsx`,
`app/ui/src/StatusBar.tsx`, `app/ui/src/workspace/SettingsView.tsx`,
`app/ui/src/notify.ts`, `app/ui/src/api.ts`, `app/ui/src/App.css`, `app/src-tauri/src/lib.rs`,
`app/src-tauri/Cargo.toml`, `app/src-tauri/capabilities/default.json`; Tests:
`app/ui/tests/attention/*.test.ts(x)`, `app/src-tauri/tests/capabilities.rs`.

**Interfaces:** `attention.ts` exports `type Attention = "needsYou" | "finished" | "failed"` and
`nextAttention(prev: Attention | null, event: AgentEvent, shown: boolean, pending: number):
Attention | null` where `pending` is the number of requests still waiting after the event.
Rules: a request event → `needsYou`; `requestCancelled` or an answer leaving `pending === 0` →
the state before the request (or null); `turnEnd` with `isError` false → `finished` unless
`shown` or `pending > 0`; `turnEnd` with `isError` true, `error`, or `closed` while not shown →
`failed`; `needsYou` always wins while `pending > 0`; showing the tab clears `finished` and
`failed`. `notify.ts` exports `notifyAttention(title: string, state: Attention): Promise<void>`
which posts an OS notification with body "needs your input" / "finished" / "failed" only when the
window is not focused and the setting is on (localStorage `peroun.notifications`, default on),
and `setBadge(count: number)`; both swallow platform errors. Labels: "Needs you", "Finished",
"Failed". Status bar button named "<n> need you" (n ≥ 1); hidden at 0.

**Behaviour:** Tab and Live sessions row show the marker with icon and label (accessible
description on the tab, label text in the row). The badge count equals the sessions in
`needsYou`. Notification body never includes agent or user text. Settings has a Notifications
section with a checkbox named "Notify me when a session needs me or finishes".

**Tests:** attention — `request_sets_needs_you`, `cancel_restores_previous`,
`turn_end_unseen_is_finished`, `turn_end_shown_is_none`, `error_unseen_is_failed`,
`needs_you_wins_while_pending`, `showing_clears_finished_and_failed`; UI — `tab_shows_marker_label`,
`live_row_shows_state_label`, `status_bar_counts_and_focuses_first`,
`notification_only_when_unfocused_and_enabled`, `notification_body_has_no_agent_text`,
`badge_counts_needs_you`, `settings_toggle_persists`; Rust — `notification_permission_granted`.

### P2-T24: Dialogs, demo screens and verification

**Files:** `app/ui/src/workspace/NewSessionDialog.tsx`, `app/ui/src/profiles/*.tsx`,
`app/ui/src/App.css`, `app/ui/demo.html`, `app/ui/src/demo/*.tsx`, `app/ui/vite.config.ts`;
Tests: `app/ui/tests/dialogs/*.test.tsx`.

**Behaviour:** Dialogs use the overlay surface, a title, grouped labelled fields with help text,
inline validation messages and one primary button; existing roles and names stay. A dev-only
`demo.html` entry (never in the production build — the budget step checks `index.html` only, and
the build input excludes it) renders the shell with synthetic data in fixed states (empty app,
two panes with chat including cards, tool group, diff and hooks, attention states on tabs and
Live sessions, settings) so the look can be
reviewed in a browser in both themes.

**Tests:** `dialog_fields_have_labels_and_help`, `inline_validation_messages`,
`one_primary_button_per_dialog`.

- [ ] Gates: `cargo xtask check` (with the budget step), `cargo xtask linux`,
  `cargo xtask windows-check`.
- [ ] Visual review: screenshots of each demo state in light and dark at 1280×800 and 900×700,
  reviewed against the spec; findings fixed in one wave.
- [ ] `docs/verification/plan-2b.md`; changelog fragments; version 0.3.0.
