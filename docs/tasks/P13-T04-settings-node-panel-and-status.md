---
id: P13-T04
title: "Settings, the Node panel and the status bar"
plan: plan-13-release-1-3-0
status: planned
depends_on: [P13-T02]
test_commit: null
feat_commit: null
---

# P13-T04: Settings, the Node panel and the status bar

Lane B, branch `lane/p13-b` from `lane/p13-int` after P13-T02's merge. Spec S1, K4, K5, N5,
H1, C3, L3; Limits; Budgets; Decisions 4–6, 14.

## Files

- Modify: `app/ui/src/workspace/settingsFolds.tsx`, `workspace/settings13/KeepAwakeRows.tsx`,
  `workspace/NodePanel.tsx` (+ new `workspace/node-panel.css`), `workspace/activityReport.ts`,
  `StatusBar.tsx`, `keyboard.ts`, new `workspace/needYouCycle.ts`, `chat/ChatView.tsx` (the
  header's two labels only), `App.css` (L3 and the indicator), `demo/release130.ts`
- Tests: `app/ui/tests/setup.ts` (the seed: after every `localStorage.clear()` and before each
  test, `peroun.settingsFolded` = `[]`, as `peroun.collapseGroupsByDefault` is seeded); the
  named `p12-settings` tests below changed by the test author; new `app/ui/tests/p13-*/**`
- Changelog: `changelog.d/settings-folded.changed.md`, `changelog.d/node-guide-panel.added.md`,
  `changelog.d/keep-awake-panel.added.md`, `changelog.d/next-session-key.added.md`,
  `changelog.d/chat-header.changed.md`

## Behaviour

- **S1.** `parse` in `settingsFolds.tsx` returns all eight ids for an absent value, invalid JSON
  or a non-list; `[]` and lists as today.
- **K4.** `KeepAwakeRows`: the two checkboxes and the notes of the spec, word for word, reading
  and writing the core settings through the existing settings calls; the second disabled while
  the first is off; on Linux (the platform helper) the display box is replaced by its note.
- **K5.** `StatusBar` shows `<button className="status-awake" aria-label="Keeping the computer
  awake: 2 sessions working">` with an icon while `powerState().held` (and `onPowerState`
  updates); clicking opens Settings with Sessions unfolded and scrolled to.
- **activityReport.** `useActivityReport` derives the working, waiting and continue lists from
  the attention store, the terminal notice states and `pendingContinues()`, and calls
  `activityReport` when the lists change (compared by keys), at most once per 250 ms.
- **N5.** `NodePanel` calls `nodeStatus(false)` once per window (shared promise); renders nothing
  for `ok`; otherwise the spec's words, the per-system line (the platform helper), Copy buttons
  named "Copy the install command" and "Copy the address", the folder fold "Looked in N
  folders", "Check again" (calls `nodeStatus(true)`; while it runs the button reads "Checking…"
  and is disabled; after: "Still not found" in a `role="status"` line, or the panel goes) and
  "Not now" (`peroun.nodePanelHidden` = the state and date; `endingSoon` stays hidden until 30
  days before its date).
- **H1.** The header's path drops its last segment (and the separator before it, `/` or `\`)
  when that segment equals the name; `title` on the name and the full path's `title` kept.
- **C3.** `nextSession` and `previousSession` actions in `MORE` with J, the primary modifier and
  Shift (previous adds Alt; the Alt check changes only for that row); `needYouCycle.ts`:
  `cycleOrder(sessions, now)` (Needs you by mark time, then Finished unseen by finish time),
  `nextOf(order, current, dir)`; a press within 5 s of the last keeps the last order. The status
  bar's button uses the same cycle; its title per the spec.
- **L3.** `.group-toggle::before` with `/ ""` alternative text, both states.
- **Demo** scenes `p13-settings-folded` (Settings at a first start), `p13-node-missing` (the start
  with the panel, `missing`), `p13-node-old` (Settings → Agents, `tooOld`, 20.11.1),
  `p13-keep-awake` (the indicator, two working).

## Tests

UI tests by role and name; Settings and App through `tests/theme/harness.ts`; `../../src/api`
mocked.

Changed by the test author in `app/ui/tests/p12-settings/folds.test.tsx`:
`bad_storage_folds_nothing` (the seven bad values now fold all eight; `"[]"` folds none; the
unknown-ids part kept), `other_windows_follow` (`otherWindow(null)` folds all eight),
`a_refused_write_folds_here_only` (the stored value stays `"[]"`, not `null`). Nothing else.

`app/ui/tests/p13-settings/`:

- `a_first_start_folds_every_category`: key removed; eight toggles `aria-expanded="false"`; the
  button reads "Unfold all"; no category's content rendered.
- `unfolding_one_stores_the_rest`: key removed, open Sessions: stored list is the seven others
  in category order.
- `an_empty_list_keeps_all_open`: `[]` stored: all eight open.

`app/ui/tests/p13-awake/`:

- `the_rows_read_and_write_the_settings`: both boxes checked from mocked settings; unticking the
  first writes `keepAwake: false` and disables the second.
- `linux_shows_the_desktop_note`: platform linux: no "Let the display sleep" box; the note's text.
- `the_indicator_follows_the_state`: `powerState` held with 2: a button named "Keeping the
  computer awake: 2 sessions working"; an `onPowerState` push `held: false` removes it; 1 reads
  "1 session working".
- `the_indicator_opens_sessions_settings`.
- `the_report_is_sent_on_change_only`: two identical attention updates send one
  `activityReport`; a new working session sends a second with its key and name.

`app/ui/tests/p13-node/`:

- `ok_shows_nothing`; `missing_shows_the_guide` (title, the macOS line `brew install node`, the
  address as text, no `a` element with that address); `too_old_names_the_version`
  ("Found: 20.11.1 at /fake/bin/node", title "Node.js 22 or later is needed");
  `ending_soon_names_the_date`; `copy_buttons_copy` (clipboard mock receives the line and the
  address); `check_again_rechecks` (`nodeStatus(true)` called, "Checking…" while pending,
  "Still not found" after); `check_again_ok_closes`; `not_now_hides_until_next_start`;
  `windows_and_linux_lines` (platform mocks).

`app/ui/tests/p13-header/`:

- `equal_last_segment_is_dropped` (`/fake/projects/app`, name `app` → `/fake/projects`; Windows
  `C:\fake\app` → `C:\fake`); `different_name_keeps_the_path`; `the_name_has_a_tooltip`.

`app/ui/tests/p13-next/`:

- `the_key_table_has_both_actions` (`actionFor` for ⌘⇧J and ⌘⌥⇧J on mac, Ctrl+Shift+J and
  Ctrl+Alt+Shift+J elsewhere; no other action on J); `the_order_is_needs_you_then_finished`;
  `the_order_is_kept_within_five_seconds` (fake timers); `the_button_cycles_and_names_the_key`;
  `the_shortcuts_list_shows_the_key`.

`app/ui/tests/p13-groups/`: `group_toggle_names_have_no_chevron` (the computed `content` of
`.group-toggle::before` in `App.css`, read as text, holds `/ ""` in both states).
`app/ui/tests/demo/release130-scenes.test.tsx`: the four states render, are listed with
descriptions, and hold no brand names.

## Gate

`cargo xtask check --fast`; `cd app/ui && npx vitest run && npx tsc --noEmit`. Budgets:
`SettingsView` 7 KiB, `NodePanel` 4 KiB; first chunk within the lane's 500 B of the spec's
allowance; `App.css` under 1 KiB of new rules.
