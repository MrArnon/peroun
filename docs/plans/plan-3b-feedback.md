# Fix pass Implementation Plan (Plan 3b)

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development to
> implement this plan task by task, with the blind-test protocol. Each task's status and its full
> detail live in `docs/tasks/<id>-<slug>.md`; this plan carries the rules shared by all of them.

**Goal:** Answer the owner's feedback on 0.5.0 with fixes only: a window that never scrolls as a
page, an available plugins list that works at thousands of rows, a real "…" menu, chat cards that
hold long text, and notifications that arrive or say why not. Release 0.5.1.

**Architecture:** layout rules in `app/ui/src/App.css` and the window's minimum size; the
available list, its details and a marketplace filter in `app/ui/src/extensions/plugins/`; one
shared floating menu layer in `app/ui/src/extensions/parts/`, used by the "…" menu and the install
menu; a host command in a new `app/src-tauri/src/notify.rs` that checks what the system can tell,
then shows the notification through the existing notification plugin and reports the outcome.

**Tech stack:** as before. Two direct Rust dependencies that are already in the lockfile, each in a
`#[cfg]` target section: `notify-rust` on Linux and the BSDs, `windows` on Windows. The UI drops
`@tauri-apps/plugin-notification`.

**Spec:** this plan and its task files. No separate spec: every item is a fix of shipped behaviour.

## Context

The owner used 0.5.0 on 2026-12-25 and sent four screenshots with these findings. The screenshots
show the owner's own plugins and folders, so the repository describes them only in general terms.

| Finding | Cause found | Task |
| --- | --- | --- |
| The Plugins and MCP views can be scrolled down past the app into empty space, and parts of the window stay blank after a resize | `.app` is `100vh` tall, but `html`, `body` and `#root` can scroll, so a floating layer that sticks out (an open menu near the bottom) makes the page scroll; after a resize the scrolled page shows the blank area under the app | P3-T13 |
| The available plugins list is not comfortable to use | Rows have no compact layout: the full description wraps under each name, the install button moves with the name's length, and the list is a fixed 480 px box nested inside the scrolling panel; no way to narrow it by marketplace; available plugins have no details | P3-T14 |
| The buttons in the "…" menu do not look alike and look broken | `.ext-menu-list` has no column layout and its items keep the global button style, so they sit in a row as boxed buttons; the menu is not portalled (the install menu is), so the scroll box clips it on the last rows | P3-T15 |
| Text runs outside its box | The question card's `fieldset` keeps the browser's `min-width: min-content`, so a long path or URL in an option sets the card's width; other cards wrap only where spaces allow | P3-T16 |
| No notification arrives when a session needs the owner | `notify.ts` sends only while the window is unfocused, so a session in a background tab of a focused window never notifies; every error is swallowed, and on desktop the plugin reports permission as granted and drops delivery errors, so nothing tells the owner why | P3-T17 |

Owner decisions on 2026-12-25:

- Fixes only in 0.5.1. Mode colours come later, in their own design pass.
- The browser demo with Playwright is allowed for the visual check of this release, at
  1280×800, 900×700 and 1280×1200, in light and dark, including after a resize.
- Tag and push the release without asking.

## Global Constraints

- In-app and public text names no brand or product: no agent, provider or model family names in
  Peroun's own strings. Operating systems may be named where a hint needs them. Tests use
  synthetic names ("plugin-0001", "alpha-market").
- Initial JS ≤ 170 KiB gzip -9, CSS ≤ 20 KiB gzip -9; the lazy `ExtensionsView` chunk ≤ 30 KiB
  (bundle budget gate). At 0.5.0: 165.1 KiB, 7.7 KiB and 18.1 KiB.
- No network calls or telemetry from Peroun. The available plugins list still loads only when the
  user asks; opening an available plugin's details runs no command.
- Notifications carry the session's name (as its tab shows it) and a fixed state word, never agent
  or user text. Failure reasons cross IPC as fixed codes and render as fixed phrases, never as raw
  system error text.
- Light and dark follow the OS; text at AA (4.5:1), meaningful graphics at 3:1, in both themes;
  colour is never the only signal; every control has an accessible name and works from the keyboard
  with visible focus; animation only when `prefers-reduced-motion` is not `reduce`.
- New styles use only existing `var(--…)` tokens: no hex colours, no new tokens.
- Existing roles and accessible names stay unless a task says otherwise. The keyboard and screen
  reader rulings of P3-T09 and P3-T10 (menu keys, focus after install and uninstall, the focusable
  "Installed", Tab reaching virtual rows) keep holding.
- Dependency changes only as P3-T17 lists them.
- Synthetic test data only; never content from real agent session files or the owner's machine.
- Each feature task adds one changelog fragment in `changelog.d/` with the name its task file gives.
- Commits: `test(<id>): …` from the test author, then `feat(<id>): …`; signed off (`-s`) with the
  trailer `Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>`; identity MrArnon
  `<max.polyakov.vrn@gmail.com>` only. Never `git stash`, never amend, never `--no-verify`, always
  explicit pathspecs. Full SHAs in task front matter.
- Comments say why, briefly; no task ids in code, comments or test names.

## Review Focus

1. A session needs you while Peroun has focus and the session's tab sits behind another tab: a
   notification goes out. The same session as the active tab of a pane that is not focused: none
   (P3-T17, `notifies_when_the_tab_is_hidden_in_a_focused_window`).
2. A notification attempt fails or the system blocks it: Settings says so in a fixed phrase, and
   no system error text, agent text or user text reaches the webview (P3-T17,
   `failure_reasons_are_fixed_codes`).
3. The "…" menu on the last row of a scrolled list opens upward, whole, outside the scroll box;
   scrolling the list or resizing the window closes it and focus returns to its button (P3-T15).
4. A click on a scope in an available row's install menu installs and never opens that row's
   details: React events bubble through the portal to the row (P3-T14,
   `clicks_on_install_or_its_menu_do_not_open_details`).
5. 5,000 available plugins: the DOM holds a window of rows, search and the marketplace filter
   narrow it, and Back from details returns to the same row with focus on its name (P3-T14).
6. `html`, `body` and `#root` never scroll, at any window size, with a menu open near the bottom,
   and after the window is resized (P3-T13; checked in the browser by P3-T18).
7. A question option or permission input holding a 300-character path or URL with no spaces
   wraps inside its card at 900 px (P3-T16; P3-T18 screenshots).
8. Windows' "blocked" check reads the setting of the same app id the toast is shown under; Linux
   reports a missing notification service; macOS, which cannot tell, says "Sent" with a hint rather
   than claiming the notification was seen (P3-T17).

## Lanes

The tasks run in parallel worktrees, one per lane. No two lanes edit the same file; tasks within a
lane run in the order listed, and each task's `depends_on` records that order.

| Lane | Tasks, in order | Files the lane owns |
| --- | --- | --- |
| A — layout and text | P3-T13 → P3-T16 | `app/ui/src/App.css`; `app/src-tauri/tauri.conf.json` (the main window's `minWidth` and `minHeight` only); tests: new `app/ui/tests/layout/**`, new `app/src-tauri/tests/window_config.rs` |
| B — available plugins | P3-T14 | `app/ui/src/extensions/plugins/AvailableList.tsx`, `PluginsPanel.tsx`, `text.ts`, `plugins.css`, new `AvailableDetails.tsx`, new `MarketplaceFilter.tsx`; tests: new `app/ui/tests/extensions/plugins/available-*.test.ts(x)`, additions to `app/ui/tests/extensions/plugins/helpers.ts` |
| C — menus | P3-T15 | `app/ui/src/extensions/parts/ActionsMenu.tsx`, `useMenu.ts`, new `MenuLayer.tsx`; `app/ui/src/extensions/extensions.css`; `app/ui/src/extensions/plugins/InstallMenu.tsx`; tests: new `app/ui/tests/extensions/menus/**`, `app/ui/tests/extensions/shell/menu-scroll.test.tsx` |
| D — notifications | P3-T17 | `app/ui/src/notify.ts`, `app/ui/src/api.ts`, `app/ui/src/workspace/Workspace.tsx`, `attention.ts`, `store.ts`, `SettingsView.tsx`; `app/ui/package.json`, `package-lock.json`; `app/src-tauri/src/lib.rs`, new `app/src-tauri/src/notify.rs` (or `notify/` with `#[cfg]` submodules), `app/src-tauri/Cargo.toml`, `Cargo.lock`, `app/src-tauri/capabilities/default.json`, `THIRD_PARTY_NOTICES.md` (regenerated); tests: `app/ui/tests/attention/**`, new `app/ui/tests/notifications/**`, `app/src-tauri/tests/capabilities.rs`, new `app/src-tauri/tests/notify.rs` |
| — (after the lanes) | P3-T18 | `app/ui/src/demo/**`, `app/ui/tests/demo/**`, the dead `.plg-menu-*` rules in `app/ui/src/extensions/plugins/plugins.css`, `docs/verification/plan-3b.md`, `docs/tasks/P2-T16-manual-checks-on-a-real-desktop.md`, `CHANGELOG.md`, `changelog.d/**` (removal), version files, `README.md` (version in the Linux commands), `docs/tasks/**` front matter |

Each task also adds its own `changelog.d/<name>.<kind>.md`; the names differ, so they never clash.

Merge order: the lanes merge in any order, each after its own final `cargo xtask check` on a
rebase onto `main`. P3-T18 starts on `main` after all four lanes have merged.

Cross-lane facts that hold without shared files:

- Lane B renders `InstallMenu` with its current props (`name`, `folderChosen`, `pending`,
  `onInstall`) and never edits it; Lane C keeps those props and the accessible names.
- Lane C's layer closes when any ancestor of its button scrolls, so it works whether the available
  list has its own scroller (before Lane B) or the panel scrolls it (after).
- Lane C moves the layer's styles to `extensions.css` as `.ext-menu-layer` and `.ext-menu-hint`;
  the old `.plg-menu-layer` and `.plg-menu-hint` rules in `plugins.css` become unused and P3-T18
  deletes them, since `plugins.css` belongs to Lane B.
- Lane A's `overflow: hidden` on the page does not clip `position: fixed` layers, and no other lane
  needs a page that scrolls.
- Lane D is the only lane that touches `app/ui/src/workspace/` and the Rust app.

---

### P3-T13: The page never scrolls (Lane A, first)

**Files:** `app/ui/src/App.css`, `app/src-tauri/tauri.conf.json`; Tests:
`app/ui/tests/layout/viewport-css.test.ts`, `app/src-tauri/tests/window_config.rs`.

**Behaviour:** `html`, `body` and `#root` are locked to the viewport with no scrolling and no
overscroll bounce; `.app` fills `#root` instead of `100vh`; only panels scroll; the layout follows
the window at every size, including after a resize; the main window has a minimum size of 720×480.

**Tests:** `page_is_locked_to_the_viewport`, `app_fills_its_root`, `no_viewport_heights`,
`main_column_can_shrink`, Rust `main_window_has_a_minimum_size`.

### P3-T16: Long text wraps inside chat cards (Lane A, second)

**Files:** `app/ui/src/App.css`; Tests: `app/ui/tests/layout/card-text-css.test.ts`.

**Behaviour:** the question card's fieldset can shrink; cards, card inputs, option descriptions,
user bubbles and tool details wrap long paths and URLs; Markdown code blocks and tables scroll
inside their own box; the "Other" answer field fits its card.

**Tests:** `question_fieldset_can_shrink`, `cards_wrap_long_words`, `card_inputs_wrap_paths`,
`option_description_sits_under_its_option`, `other_answer_field_fits`,
`markdown_blocks_scroll_inside_the_card`, `tool_details_and_bubbles_wrap`.

### P3-T14: An available plugins list for thousands of rows (Lane B)

**Files:** `app/ui/src/extensions/plugins/AvailableList.tsx`, `PluginsPanel.tsx`, `text.ts`,
`plugins.css`, new `AvailableDetails.tsx`, new `MarketplaceFilter.tsx`; Tests:
`app/ui/tests/extensions/plugins/available-list.test.tsx`, `available-details.test.tsx`,
`available-css.test.ts`.

**Behaviour:** compact rows (name, muted "from <marketplace>", Install on the same line, the
description clamped to two lines); one scroll area, the panel's; search over name, id, marketplace
and description for both lists; a marketplace filter; the row or its name opens details with the
full description, the context cost the list already holds and the install menu; Back returns to
the same row.

**Tests:** `available_row_is_compact`, `thousands_of_rows_render_a_window`,
`search_matches_name_id_marketplace_and_description`, `marketplace_filter_narrows_the_list`,
`filter_resets_when_its_marketplace_is_gone`, `row_or_name_opens_details`,
`clicks_on_install_or_its_menu_do_not_open_details`, `details_show_the_full_text_and_cost`,
`details_open_without_a_command`, `install_from_details`, `back_returns_to_the_row`,
`details_text_rendered_inert`, `one_scroll_area`, `row_styles_keep_install_on_the_line`.

### P3-T15: The "…" actions menu (Lane C)

**Files:** `app/ui/src/extensions/parts/ActionsMenu.tsx`, `useMenu.ts`, new `MenuLayer.tsx`,
`app/ui/src/extensions/extensions.css`, `app/ui/src/extensions/plugins/InstallMenu.tsx`; Tests:
`app/ui/tests/extensions/menus/*.test.ts(x)`, `app/ui/tests/extensions/shell/menu-scroll.test.tsx`.

**Behaviour:** a vertical popover of menu items (not boxed buttons) in a fixed layer portalled out
of every scroll box, placed under its button and flipped up near the bottom, never past the left
edge; it closes when an ancestor scrolls or the window resizes; Tab and Escape return to the
button. One shared `MenuLayer` serves the "…" menu and the install menu; every panel that uses
`ActionsMenu` gets it.

**Tests:** `menu_is_a_vertical_list_of_items`, `actions_menu_renders_outside_its_scroll_box`,
`actions_menu_opens_below_or_flips_above`, `actions_menu_stays_inside_the_left_edge`,
`actions_menu_closes_on_ancestor_scroll_and_resize`,
`actions_menu_stays_open_when_unrelated_content_scrolls`, `tab_and_escape_return_to_the_button`,
`actions_menu_focuses_items_without_scrolling`, `every_panel_menu_leaves_its_row`,
`one_layer_for_every_menu`.

### P3-T17: Notifications that arrive (Lane D)

**Files:** as the lane lists; Tests: `app/ui/tests/attention/notify.test.ts` (rewritten),
`app/ui/tests/attention/attention-ui.test.tsx` (updated), new
`app/ui/tests/notifications/*.test.ts(x)`, new `app/src-tauri/tests/notify.rs`,
`app/src-tauri/tests/capabilities.rs` (updated).

**Behaviour:** a notification goes out when a session needs you, finishes or fails while it is out
of view: the window is not focused, or the session's tab is not the active tab of any pane. A new
host command checks what the system can tell (Windows: the app's toast setting; Linux and the
BSDs: a notification service on the session bus; macOS: nothing), shows the notification through
the notification plugin's Rust builder and returns `sent`, `blocked` or `failed` with a fixed
reason. Settings shows the last problem and has "Send a test notification" with the result. The
webview no longer uses the plugin's JavaScript API or holds its permission.

**Tests:** UI `sends_when_unfocused_or_hidden`, `setting_off_sends_nothing`,
`focus_check_failure_counts_as_not_focused`, `failure_is_recorded_not_thrown`,
`blocked_is_recorded`, `test_notification_ignores_setting_and_focus`,
`notifies_when_the_tab_is_hidden_in_a_focused_window`,
`visible_in_another_pane_is_passed_as_visible`, `session_visible_helper`,
`test_button_reports_sent_with_hint`, `test_button_reports_blocked_with_hint`,
`test_button_reports_failure_reason`, `problem_line_follows_the_last_attempt`,
`hint_describes_out_of_view`, `status_region_mounted_empty`, `no_plugin_api_in_the_ui`; Rust `body_is_a_fixed_word_per_kind`,
`test_kind_has_a_fixed_title`, `title_is_cleaned_and_bounded`, `blocked_shows_nothing`,
`no_service_fails_without_showing`, `unknown_readiness_still_shows`, `show_error_is_refused`,
`slow_system_times_out`, `failure_reasons_are_fixed_codes`, `kind_rejects_unknown_values`,
`badge_and_theme_permissions_granted`, `webview_has_no_notification_permission`.

### P3-T18: Verification and 0.5.1 (after the lanes)

- [ ] Gates on merged `main`: `cargo xtask check`, `cargo xtask linux`, `cargo xtask windows-check`.
- [ ] Demo scenes for the screenshots; Playwright on the demo build at 1280×800, 900×700 and
  1280×1200, light and dark, and after resizing between them; the page-scroll assertions at each
  size; findings fixed in one wave and re-shot.
- [ ] The dead `.plg-menu-*` rules deleted; manual checks added to P2-T16.
- [ ] `docs/verification/plan-3b.md`; changelog assembled; version 0.5.1; tag `v0.5.1`; push `main`
  and the tag without asking (owner, 2026-12-25).

## Deferred

- Mode colours: a colour per permission mode, copied exactly from the agent's editor extension, in
  their own design pass after 0.5.1, kept apart from the attention colours.
- Next plan, four feature groups (from the 2026-12-25 feature gap research):
  - Images, files and @-mentions: paste, drop or attach images and files to a prompt; @-mention
    files and folders, with line ranges.
  - Queue and rewind: send while a turn runs and have it queued; rewind code, fork, or rewind the
    conversation from any of your messages, through the agent's file checkpoints.
  - Change review: one diff of everything a session changed, then comments on lines sent back to
    the agent.
  - Sessions and keys: rename, archive, delete, custom groups, unread and a status filter for
    sessions; keys to cycle the mode, move to the next or previous session or prompt, and reopen a
    closed tab.
