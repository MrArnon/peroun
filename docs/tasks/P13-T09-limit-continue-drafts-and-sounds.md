---
id: P13-T09
title: "Limit continue, drafts and sounds"
plan: plan-13-release-1-3-0
status: done
depends_on: [P13-S1, P13-T02, P13-T07]
test_commit: 56342302c4d939c9e57c1e4a6d8e203dc0778507
feat_commit: 93db4e6fe471f4175c690bf9420acd73ba34331c
---

# P13-T09: Limit continue, drafts and sounds

Lane G, branch `lane/p13-g` from `lane/p13-int` after the merges of P13-T02 and P13-T07 and the
probe's amendments (the notification sound). Spec C1, C2, C4 with R1–R3; Limits; Decisions 13,
15; Amendments DR-*. Features R3, R4 and R6. If the lane runs long, C4 goes first, then C1, by a
ruling.

## Files

- Modify: `app/ui/src/chat/planLimits/PlanLimits.tsx`, `chat/limitContinue.ts`, `chat/drafts.ts`,
  `chat/sessionStore.ts` (the draft's load and save), `chat/Composer.tsx` (the 500 ms save and
  the attachments line), `workspace/draftMarks.tsx`, `workspace/settings13/DraftsRow.tsx`,
  `workspace/settings13/SoundRows.tsx`, `app/ui/src/notify.ts` (the sound argument),
  `app/src-tauri/src/notify.rs` (`show_with`,
  `notify_with_sound`), `demo/release130Drafts.ts`
- Changelog: `changelog.d/continue-drafts-sounds.added.md`

## Behaviour

- **C1.** Each entry carries its `at` in `setContinues`. A turn that ends on a reached limit with a
  known `resetsAt` shows "Continue at HH:MM"
  (local, reset + 60 s, in `time.ts`'s form). Pressed: `schedule(key, at, text)` with the box's
  text or "Continue." and the box cleared; the notice reads "Continues at HH:MM" with "Cancel".
  At `at` it calls the sender ChatView registered (`registerSender`), which sends when idle and
  queues when running, then forgets the entry. A later report with a new reset for the same limit
  moves `at` once; a second move is ignored. "Cancel" puts the text back; closing the tab or the
  session ending removes the entry. Every change calls `setContinues` with the entries as
  `SessionRef`s (state `continue`). No sender registered at `at` (the tab closed): dropped.
- **C2.** `draftKeyOf({ agent, folder, id, liveKey? })` (`null` when `id` is null and there is
  no `liveKey`, as for a history row with no id): `a:<agent>|<folder>|<id>` in
  `localStorage` (`peroun.drafts`) when `id` (the agent's session id, else the resume id) is
  known, else `l:<liveKey>` in `sessionStorage` (survives a reload, not a restart); `agent` is
  `claude-code` for the default agent, as the history rows name it. The composer gets its
  `draftKey` as a prop (P13-T02 computes it); when it changes from `l:` to `a:`, the live draft
  moves unless a non-empty `a:` entry exists (then the `a:` entry wins and the box shows it).
  `fillUnlessDraft(draftKey, text)` fills only an empty box (Resume and continue). The store:
  `{ [key]: { text, at, attachments } }`, at most 200 entries (newest `at`
  kept), text over 64 KiB not kept, entries older than 7 days dropped on load, and on load an
  agent-keyed entry whose session the session list no longer holds is dropped; every storage error
  caught and ignored. The composer
  saves 500 ms after the last keystroke, clears on send and on the tab's close; a session opened
  from the list or resumed loads its draft; `attachments` true shows "Attachments were not
  kept" under the box until the next edit. `DraftMark({ draftKey, id })`: the `pencil` icon
  with the tooltip "Unsent draft" and the text as its element's content (the row's
  description). `DraftsRow`: "Forget unsent drafts"; after it a `role="status"` line "Unsent
  drafts forgotten".
- **C4.** `SoundRows`: a `fieldset` with the legend "Play a sound", ticks "Needs you" (on),
  "Finished" (off), "Failed" (on) in `peroun.notifySounds`, the note "Where the system supports
  it", all disabled while notifications are off. The window computes `sound` for each
  notification from its kind's tick and passes it to `notifySend`; the test kind plays when any
  tick is on. `notify_with_sound` shows the notification with the system's default sound when
  `sound` (PR6: `.sound("NSUserNotificationDefaultSoundName")` on macOS, `.sound("Default")` on
  Windows, case-sensitive, `.sound("message-new-instant")` on Linux, which the server may
  ignore), and makes no `.sound` call otherwise (silent; never `"default"`). In front (the in-window
  notice), no sound: Peroun opens no audio stream.

## Tests

`app/src-tauri/tests/notify_sound.rs` (a recording `Notifier` implementing `show_with`):
`sound_true_plays`, `sound_false_is_silent`, `the_sound_name_per_system` (the pure
`sound_name(os) -> &str` gives the three PR6 names; `default` never),
`the_body_still_carries_no_text`,
`a_timeout_still_answers` (as `notify_with`).

`app/ui/tests/p13-continue/` (fake timers; `registerSender` captured; `setContinues` spied):
`a_reached_limit_offers_continue` ("Continue at 14:06" for a 14:05 reset; none without a reset;
none when not reached); `pressing_sends_once_at_the_time` (at 14:05:59 no call; at 14:06 the
sender called once with the text; never again); `an_empty_box_sends_continue_dot`;
`cancel_puts_the_text_back`; `a_new_reset_moves_it_once`; `closing_the_tab_drops_it`;
`continues_are_listed_then_cleared` (after the send, `setContinues([])`).

`app/ui/tests/p13-drafts/`: `a_draft_is_saved_after_typing_stops` (499 ms nothing; 500 ms
stored under the agent key); `a_new_session_draft_goes_to_session_storage`;
`the_draft_moves_when_the_agent_names_the_session`;
`an_existing_agent_draft_is_not_overwritten`;
`a_resumed_session_loads_its_draft_before_the_agent_reports`
(a `draftKey` built from the resume id); `fill_unless_draft_keeps_a_draft`; `send_clears_it`;
`a_listed_session_gets_its_draft`; `another_folder_never_gets_it` (same agent session id, other
folder: empty box); `attachments_line_shows_once`; `two_hundred_newest_are_kept`;
`a_text_over_64_kib_is_not_kept`; `week_old_drafts_are_dropped`;
`a_session_gone_from_the_list_drops_it`;
`blocked_storage_is_quiet` (setItem throws: no alert, typing works);
`the_row_describes_its_draft` (`toHaveAccessibleDescription` holds "Unsent draft");
`forget_clears_all_and_the_marks`.

`app/ui/tests/p13-sounds/`: `the_ticks_are_a_named_group` (`group` "Play a sound");
`defaults`; `a_tick_writes_its_key`; `disabled_while_notifications_are_off`;
`the_sound_follows_the_tick` (a Finished notification sends `sound: false` by default, `true`
after ticking); `the_note_is_shown`.

`app/ui/tests/demo/release130-drafts-scenes.test.tsx`: `p13-limit-continue` ("Continues at 14:06
· Cancel") and `p13-drafts` (two rows with pencils) render; no brand names.

## Gate

`cargo xtask check --fast`; clippy; `cargo xtask windows-check`; targeted tests; `cd app/ui &&
npx vitest run && npx tsc --noEmit`. Budgets: `PlanLimits` 4 KiB, `limitContinue` 2 KiB,
`SettingsView` within 7 KiB with lanes B and F; the lane's first-chunk share 300 B (the pencil
and the drafts store).
