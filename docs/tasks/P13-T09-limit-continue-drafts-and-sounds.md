---
id: P13-T09
title: "Limit continue, drafts and sounds"
plan: plan-13-release-1-3-0
status: planned
depends_on: [P13-T02]
test_commit: null
feat_commit: null
---

# P13-T09: Limit continue, drafts and sounds

Lane G, branch `lane/p13-g` from `lane/p13-int` after P13-T02's merge. Spec C1, C2, C4; Limits;
Decisions 13, 15; the probe's notification sound amendment. Features R3, R4 and R6 of the
research. If the lane runs long, C4 goes first, then C1 (the research's cut order), by a ruling.

## Files

- Modify: `app/ui/src/chat/planLimits/PlanLimits.tsx`, `chat/limitContinue.ts` (the stub
  becomes the timer store), new `chat/drafts.ts`, `chat/sessionStore.ts` (the draft's load and
  save), `chat/Composer.tsx` (the 500 ms save and the attachments line),
  `workspace/draftMarks.tsx`, `workspace/settings13/DraftsRow.tsx`, `workspace/settings13/
  SoundRows.tsx`, `app/src-tauri/src/notify.rs` (the sound per kind), `demo/release130Drafts.ts`
- Changelog: `changelog.d/continue-drafts-sounds.added.md`

## Behaviour

- **C1.** A turn that ends with a reached limit whose `resetsAt` is known shows "Continue at
  HH:MM" (local, reset + 60 s, 24-hour or the locale's form as `time.ts` gives). Pressed:
  `limitContinue.schedule(key, at, text)` with the box's text or "Continue." and the box cleared;
  the notice reads "Continues at HH:MM" with "Cancel". At `at` it calls `enqueue(key, message)`
  once and forgets the entry. A later plan-limit report with a new reset for the same limit
  moves `at` once (a second move is ignored). Closing the tab, the session ending or "Cancel"
  removes it (the text goes back into the box on "Cancel"). `pendingContinues()` lists the
  entries as `SessionRef`s; `subscribeContinues` tells on change. Timers run in the chat chunk;
  a window reload loses them (the notice offers the button again).
- **C2.** `drafts.ts`: `loadDraft(key)`, `saveDraft(key, text, hadAttachments)`,
  `clearDraft(key)`, `forgetAll()`, `hasDraft(key)`, `subscribe(fn)`; `peroun.drafts` as the
  spec says (200 newest by `at`, texts over 64 KiB not kept, every storage error caught and
  ignored). The composer saves 500 ms after the last keystroke, clears on send and on the tab's
  close; a restored tab loads its draft into the box; `hadAttachments` shows "Attachments were
  not kept" under the box until the next edit. `DraftMark`: a pencil icon, name and tooltip
  "Unsent draft", shown while `hasDraft`. `DraftsRow`: "Forget unsent drafts" (a button; after
  it, its `role="status"` line reads "Unsent drafts forgotten").
- **C4.** `SoundRows`: "Play a sound", the three ticks (spec words and defaults), the note
  "Where the system supports it", writing `soundNeedsYou`, `soundFinished`, `soundFailed`.
  `notify_send` reads the kind's setting: on — the system's default sound on the notification;
  off — a silent one, per the probe's per-system findings. The test kind plays the sound when
  any tick is on.

## Tests

`app/src-tauri/tests/notify_sound.rs` (a recording `Notifier` that now also records the sound
choice through a new `show_with(title, body, sound: bool)` trait method, defaulting to `show`):
`needs_you_plays_by_default`, `finished_is_silent_by_default`, `failed_plays_by_default`,
`a_tick_off_silences_its_kind`, `the_body_still_carries_no_text` (as today).
`app/ui/tests/p13-continue/` (fake timers, `../../src/api` mocked, `chat/queue` spied):

- `a_reached_limit_offers_continue` ("Continue at 14:06" for a 14:05 reset); none without a
  reset time; none for a limit not reached.
- `pressing_queues_the_box_text_once_at_the_time` (at 14:05:59 no `enqueue`; at 14:06 one, with
  the text; never again).
- `an_empty_box_sends_continue_dot`; `cancel_puts_the_text_back`;
  `a_new_reset_moves_it_once`; `closing_the_tab_cancels`; `pending_continues_are_listed`.

`app/ui/tests/p13-drafts/`:

- `a_draft_is_saved_after_typing_stops` (499 ms: nothing; 500 ms: stored);
  `send_clears_it`; `a_restored_tab_gets_its_draft`; `attachments_line_shows_once`;
  `two_hundred_newest_are_kept`; `a_text_over_64_kib_is_not_kept`;
  `blocked_storage_is_quiet` (setItem throws: no alert, typing works);
  `the_row_shows_a_pencil_named_unsent_draft`; `forget_clears_all_and_the_marks`.

`app/ui/tests/p13-sounds/`: `the_three_ticks_and_their_defaults`, `a_tick_writes_its_setting`,
`the_note_is_shown`.
`app/ui/tests/demo/release130-drafts-scenes.test.tsx`: `p13-limit-continue` (the notice with
"Continues at 14:06 · Cancel") and `p13-drafts` (two rows with pencils) render; no brand names.

## Gate

`cargo xtask check --fast`; clippy; `cargo xtask windows-check`; targeted tests; `cd app/ui &&
npx vitest run && npx tsc --noEmit`. Budgets: `PlanLimits` + 1 KiB, `SettingsView` within 7 KiB
together with lanes B and F; the lane's first-chunk share 150 B (the pencil).
