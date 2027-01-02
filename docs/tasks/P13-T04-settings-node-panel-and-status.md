---
id: P13-T04
title: "Settings, the Node panel and the status bar"
plan: plan-13-release-1-3-0
status: done
depends_on: [P13-T02, P13-T07]
test_commit: e3e68a3ed6e73606f40e16b32f0343c08ebb9cee
feat_commit: a0419ef479073bea460440b243e800d165791905
---

# P13-T04: Settings, the Node panel and the status bar

Lane B, branch `lane/p13-b` from `lane/p13-int` after the merges of P13-T02 and P13-T07 (so its
tests run under jsdom 31). Spec S1, K4, K5, N5, H1, C3, L3; Limits; Budgets; Decisions 4–6, 14;
Amendments DR-*.

## Files

- Modify: `app/ui/src/workspace/settingsFolds.tsx`, `workspace/settings13/KeepAwakeRows.tsx`,
  `workspace/NodePanel.tsx` (+ new `workspace/node-panel.css`), `workspace/activityReport.ts`,
  `workspace/needYouCycle.ts`, `StatusBar.tsx`, `chat/ChatView.tsx` (the header's two labels
  only), `App.css` (L3 and the indicator), `demo/release130.ts`
- Tests: `app/ui/tests/setup.ts` (after every `localStorage.clear()` and before each test,
  `peroun.settingsFolded` = `[]`, as `peroun.collapseGroupsByDefault` is seeded); the named
  changes below; new `app/ui/tests/p13-*/**` as listed
- Changelog: `changelog.d/settings-folded.changed.md`, `changelog.d/node-guide-panel.added.md`,
  `changelog.d/keep-awake-panel.added.md`, `changelog.d/next-session-key.added.md`,
  `changelog.d/chat-header.changed.md`

## Behaviour

- **S1.** `unfoldSetting(id)` (its stub from P13-T02) removes `id` from the stored list. `parse`
  returns all eight ids for an absent value, invalid JSON or a non-list; `[]` and
  lists as today.
- **K4.** `KeepAwakeRows` (its first element `id="keep-awake"`): "Keep the computer awake while
  sessions work" (`peroun.keepAwake`, default on) and "Let the display sleep"
  (`peroun.keepAwakeDisplaySleep`, default on, disabled while the first is off), each `"1"` or
  `"0"` in window storage, a refused write changing this window only; the note "A closed lid
  (unless a Mac is on power with a display attached), a low battery or Sleep still put the
  computer to sleep."; on Linux (`osName()`) the display box is replaced by "Your desktop
  decides whether the display sleeps." and the note adds "Some desktops ignore this."; with
  `powerState().note` set, that note's text below.
- **K5.** `StatusBar` (its props from P13-T02: `onCycleNeedYou`, `onShowAwake`) shows
  `<button className="status-awake">` with the `awake` icon and the
  name and tooltip "Keeping the computer awake: N sessions working" ("1 session working") while
  `held`; it follows `onPowerState`; clicking calls `onShowAwake`.
- **Activity report.** `useActivityReport(state, names)` builds `sessions` from the Workspace
  state it is given: chat entries (`working` while a turn runs, `waiting` on Needs you), terminal
  entries, only for terminal tabs that exist (`working` while the store's `terminalWorking` holds
  the tab, dropped when it closes or its pty exits, set by the `working` hook
  event and cleared by `waiting` or `finished`; terminals have no `failed`), and `continues()`
  (with their `at`); the switches from window storage (the quit guard's
  `peroun.quitGuard` included, default on). Sent when the keyed lists or switches change, at most
  once per 250 ms, and once at mount.
- **N5.** `NodePanel({ where, status })`: nothing for `ok`; `where="start"` also nothing for
  `endingSoon`. Titles and lines as the spec. Only the current system's line (`osName()`), with
  "Copy the install command" on macOS and Windows; on Linux the sentence without a Copy button;
  "Copy the address". "Looked in N folders" as a disclosure listing them. "Check again":
  "Checking…" and disabled while `nodeStatus(true)` runs; then, still `missing` or
  `unreadable`: "Still not found"; still found but not `ok`: "Still Node.js 20.11.1" (the
  version), in a `role="status"` line; `ok`: the panel goes and the focus moves to the start
  area's first button (start) or the Agents heading's toggle (Settings). "Not now"
  (`peroun.nodePanelHidden` = state and date) hides it until the next start.
- **H1.** The path drops its last segment and the separator before it when that segment equals
  the name; a path that is only that segment after its root keeps the root (`/app` → `/`,
  `C:\app` → `C:\`). `title` on the name; the path's full `title` kept.
- **C3.** `cycle(dir, entries, now)` keeps the last press's order (module state; `resetCycle()`
  exported for tests): the order is the `needsYou` entries by `since`,
  oldest first, then the `finished` (unseen) ones by `since`; fixed at the first press and kept
  while the next press comes within 5 s (module state keyed by the last press time); it returns
  the key to open (P13-T02's Workspace hunk opens and focuses it), `null` when none. The status
  bar's button calls `onCycleNeedYou(1)`; it
  still shows only while a session needs you; its title "Show the next session that needs you
  (⌘⇧J)" on macOS, "(Ctrl+Shift+J)" elsewhere.
- **L3.** `.group-toggle::before` with `/ ""` alternative text in both states.
- **CSS**: `node-panel.css` and the indicator's rules use theme tokens only.
- **Demo** scenes `p13-settings-folded` (its storage without the key), `p13-node-missing` (the
  start, `missing`, macOS), `p13-node-old` (Settings → Agents unfolded, `tooOld`, 20.11.1),
  `p13-keep-awake` (the indicator, two working), through the fake's scene fields.

## Tests

UI tests by role and name; Settings and App through `tests/theme/harness.ts`; `../../src/api`
mocked; `osName` mocked where a system matters.

Named changes by the test author: in `app/ui/tests/p12-settings/folds.test.tsx`,
`bad_storage_folds_nothing` (the six bad values fold all eight; `"[]"` folds none; the unknown-ids
part kept), `other_windows_follow` (`otherWindow(null)` folds all eight),
`a_refused_write_folds_here_only` (the stored value stays `"[]"`, not `null`),
`the_fold_is_stored` (starts from `[]`, not `null`); in `app/ui/tests/p10-sign-in/harness.tsx`,
remove `peroun.settingsFolded` where it removes the collapse key (so
`p10-sign-in/settings.test.tsx:138,155` still count 0 entries). Nothing else.

`app/ui/tests/p13-settings/`: `a_first_start_folds_every_category` (key removed: eight toggles
`aria-expanded="false"`, "Unfold all", no content rendered); `unfolding_one_stores_the_rest`
(key removed, open Sessions: the seven others in category order); `an_empty_list_keeps_all_open`.

`app/ui/tests/p13-awake/`:

- `the_rows_default_on_and_store`: both checked with empty storage; unticking the first writes
  `peroun.keepAwake` = `"0"` and disables the second.
- `linux_shows_the_desktop_note`: no "Let the display sleep" box; both Linux sentences.
- `the_power_note_is_shown`: `powerState` with a note: its text under the rows.
- `the_indicator_follows_the_state`: held with 2: the button named "Keeping the computer awake:
  2 sessions working"; a push `held: false` removes it; 1 reads "1 session working".
- `the_indicator_calls_show_awake`.
- `the_report_is_sent_on_change_only` (the hook rendered with a state it is given): two
  identical states: one `activityReport` after the first; a new working chat session: a second, with
  its key, name, kind and state;
  ticking off keep-awake: a third with `keepAwake: false`.
- `a_terminal_is_working_between_hooks`: a state whose `terminalWorking` holds a tab, then not:
  the terminal entry appears, then goes.
- `a_working_entry_for_a_missing_tab_is_not_listed`: `terminalWorking` holds a key with no tab.
- `continues_are_reported`: `setContinues([x])`: `x` with state `continue` and its `at`.
- `unfold_setting_opens_one`: all folded, `unfoldSetting("sessions")`: only Sessions open.

`app/ui/tests/p13-node/`: `ok_shows_nothing`; `missing_shows_the_guide` (title "Node.js is
needed", macOS line `brew install node`, the address as text, no link element);
`too_old_names_the_version` ("Found: 20.11.1 at /fake/bin/node", "Node.js 22 or later is
needed"); `ending_soon_only_in_settings` (`where="start"` renders nothing; `"settings"` names 30
April 2027); `copy_buttons_copy` (clipboard mock gets the line and the address);
`linux_has_no_copy_for_the_line`; `windows_line` (`winget install OpenJS.NodeJS.LTS`);
`check_again_rechecks` ("Checking…" while pending, then "Still not found");
`check_again_still_old` ("Still Node.js 20.11.1"); `check_again_ok_closes_and_moves_focus`;
`not_now_hides_until_next_start`; `the_folders_are_listed`.

`app/ui/tests/p13-header/`: `equal_last_segment_is_dropped` (`/fake/projects/app` with `app` →
`/fake/projects`; `C:\fake\app` → `C:\fake`); `a_root_is_kept` (`/app` → `/`);
`different_name_keeps_the_path`; `the_name_has_a_tooltip`.

`app/ui/tests/p13-next/` (`cycle` called directly with entries and a `now`; `resetCycle()` in
`beforeEach`):
`the_order_is_needs_you_then_finished`; `the_order_is_kept_within_five_seconds`;
`a_press_after_five_seconds_reorders`; `previous_walks_back`; `none_returns_null`;
`the_button_calls_the_cycle_and_names_the_key` (StatusBar rendered alone: mac and other titles,
the click calls `onCycleNeedYou(1)`); `a_focused_terminal_passes_the_key` (a terminal tab
focused: ⌘⇧J reaches the app and the pty receives no data).

`app/ui/tests/p13-groups/group_toggle_names.test.ts`: `App.css` read as text: both
`.group-toggle::before` rules hold `/ ""`.

`app/ui/tests/p13-theme/tokens.test.ts`: `node-panel.css` and the new `App.css` rules hold no raw
colour (no `#`, `rgb(`, `hsl(` outside `var(`).

`app/ui/tests/demo/release130-scenes.test.tsx`: the four states render, are listed with their
descriptions, and hold no brand names.

## Gate

`cargo xtask check --fast`; `cd app/ui && npx vitest run && npx tsc --noEmit`. Budgets:
`SettingsView` 7 KiB (shared with F and G), `NodePanel` 4 KiB; the lane's first-chunk share 500 B;
`App.css` under 1 KiB of new rules.
