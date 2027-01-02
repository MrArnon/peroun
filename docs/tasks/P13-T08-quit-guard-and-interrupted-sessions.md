---
id: P13-T08
title: "The quit guard and interrupted sessions"
plan: plan-13-release-1-3-0
status: done
depends_on: [P13-T02, P13-T07]
test_commit: 5f3a3cfc56eb3e4e4568fc62cd7c6b0f6f817a8e
feat_commit: 95bb9be5c986c742e67f190a8272a4325c3be000
---

# P13-T08: The quit guard and interrupted sessions

Lane F, branch `lane/p13-f` from `lane/p13-int` after the merges of P13-T02 and P13-T07. Spec Q1,
Q2 with R2; Limits; Decisions 11, 12; Amendments DR-*. Features R1 and R2 of the research. Runs
on the hosted runners (`ci/p13-f`) before its merge.

## Files

- Modify: `app/src-tauri/src/editor/guard.rs` (the hold), `app/src-tauri/src/interrupted.rs`,
  `app/ui/src/workspace/edits.ts` (the order of the two questions), `workspace/QuitDialog.tsx`,
  `agents/InterruptedLine.tsx` + new `agents/interrupted.css`, `workspace/interruptedMarks.tsx`,
  `workspace/settings13/QuitGuardRow.tsx`, `demo/release130Quit.ts`
- Changelog: `changelog.d/quit-and-interrupted.added.md`

## Behaviour

- **Q1 core.** `GuardState::decide(user_quit, report)` (frozen by P13-T02) answers `!confirmed &&
  (dirty > 0 || (user_quit && report.quit_guard && !report.sessions.is_empty()))`, with
  `user_quit` the flag the exit path took for this request (`take_user_quit`); `should_hold()`
  stays the dirty-only rule:
  unsaved editors keep today's rule for every exit (`tests/editor_guard.rs` unchanged); working
  sessions hold only an exit from Peroun's own quit paths, never a logout or shutdown request. The
  quit event carries `{ dirty, sessions }`.
  `editor_exit` confirms as today.
- **Q1 window.** `edits.ts` decides: `dirty` > 0 first (the unsaved dialog; "Keep editing"
  ends the flow); then `askSessions(sessions)` when any: `QuitDialog` is `role="alertdialog"`
  titled "2 sessions are not finished. Quit anyway?" ("1 session is not finished. Quit
  anyway?"), the names as a list, each with its state ("working", "needs you", "continues at
  14:06" from the entry's `at`), at most 5 then "and 3 more"; "Keep working" focused and the default
  (Enter, Escape),
  then the focus returns where it was; "Quit" calls `editorExit`.
- **Q1 row.** "Ask before quitting while sessions work", `peroun.quitGuard` (`"1"`/`"0"`, on by
  default) in window storage; the activity report carries it.
- **Q2 core.** `on_turn` with an agent session id, the agent id recorded as
  `agent_id.unwrap_or("claude-code")` (the default agent's sessions carry none, and the
  history rows name it `claude-code`, DR-C-I2); dismiss and the mark use the same value: `→ running`
  writes
  `{ agentId, agentSessionId, folder, profileId, startedAt, quit: false }` to
  `<data>/interrupted.json` (the private-file writer, 0600, a temporary file then a rename,
  off the host's lock); `→ ready` or `→ closed` removes it; `waiting` keeps it. A turn whose
  session has no agent session id yet writes nothing. `mark_quit` sets `quit: true` on every
  record, writes once and freezes the store (later `on_turn` calls change nothing). `load` drops
  records older than 24 h; an unreadable file is renamed `interrupted.json.bad` (0600). No
  message text anywhere.
- **Q2 window.** `InterruptedLine({ row, canResume, onResume, onResumeAndFill })`, mounted by
  P13-T02 in both places a session opens from the list (`ListedSessionSlot`'s resume panel and
  above the default agent's `TranscriptPanel`), asks `interruptedList()` once per window (shared);
  for the row's agent,
  folder and session id it shows "Interrupted when Peroun quit" (`quit`) or "Interrupted: Peroun
  stopped
  unexpectedly" in a `role="status"` region, with "Resume", "Resume and continue" and "Dismiss".
  "Resume and continue" calls `onResumeAndFill("Continue where you stopped.")` (the box filled
  only when empty; a draft stays). Each button dismisses the record; the focus then goes to the
  new session's message box (Resume) or the resume panel's first button (Dismiss). With
  `canResume` false, or a `profileId` no longer listed, both resume buttons are
  `aria-disabled="true"` with the reason linked by `aria-describedby` ("This agent cannot resume
  a session", "This connection was deleted"); they never fall back to another connection.
- **PR5.** A logout or shutdown ends the process without `RunEvent::Exit` (macOS
  `terminate:`, Windows `WM_ENDSESSION`), so its records read "Interrupted: Peroun stopped
  unexpectedly"; no code tries to tell them apart.
- **Dismiss** calls `interruptedDismiss(agentId, folder, agentSessionId)`.
- **Mark.** `InterruptedMark({ agentId, folder, agentSessionId, id })` shows "Interrupted" on the
  history row; its element id is in the
  row's `aria-describedby`.
- **CSS** `interrupted.css` uses theme tokens only.
- **Demo** scenes `p13-quit-dialog` (two working, one waiting) and `p13-interrupted` (a listed
  session with the line, the row marked).

## Tests

`app/src-tauri/tests/quit_guard.rs`, calling `decide` with a built `ActivityReport`:
`dirty_holds_any_exit` (`user_quit` false: held);
`sessions_hold_a_user_quit`; `sessions_do_not_hold_another_exit` (no `user_quit`: not held);
`sessions_with_the_switch_off_do_not_hold`; `confirmed_does_not_hold`; `reset_clears`;
`a_kept_quit_then_a_system_exit_is_not_held` (`user_quit`, held, kept; then an exit without it,
sessions present: not held).

`app/src-tauri/tests/interrupted.rs` (a temporary data folder, an injected clock and writer):
`a_running_turn_is_recorded_without_text` (exactly the six keys);
`a_turn_without_an_agent_session_id_is_not_recorded`;
`a_default_agent_turn_is_recorded_as_claude_code` (`agent_id` `None`: the record's `agentId` is
`claude-code`);
`the_end_of_a_turn_removes_it` (`→ ready`, `→ closed`); `waiting_keeps_the_record`;
`quit_marks_every_record`; `a_close_after_quit_keeps_the_record` (`mark_quit`, then `→ closed`:
the record stays with `quit: true`); `old_records_are_dropped` (25 h);
`a_bad_file_is_set_aside`; `a_failed_write_keeps_the_old_file` (the injected writer fails: the
file on disk is unchanged); `the_file_is_private` (`#[cfg(unix)]`, mode 0600);
`dismiss_removes_one`.

`app/ui/tests/p13-quit/`: `unsaved_then_sessions` (both: the unsaved dialog first; its discard
button, then the sessions dialog); `keep_working_is_the_default` (Enter and Escape keep;
`editorExit` not called; focus returned); `quit_quits` (`editorExit` once);
`names_are_capped_at_five` (7: five names and "and 2 more"); `states_are_named`;
`one_session_reads_singular`; `the_row_stores_the_switch`.

`app/ui/tests/p13-interrupted/`: `a_quit_record_shows_its_line`;
`a_transcript_session_shows_its_line` (a default-agent row: the line above the transcript);
`another_folder_shows_no_line` (same agent and session id, other folder);
`a_default_agent_row_matches_a_claude_code_record`; `a_crash_record_says_so`;
`resume_and_continue_fills_and_never_sends` (`onResumeAndFill` with the text; no send call);
`dismiss_removes_line_and_mark`; `no_resume_is_aria_disabled_with_a_reason`;
`a_deleted_connection_disables_resume`; `the_list_is_asked_once_per_window`;
`the_mark_describes_the_row` (`toHaveAccessibleDescription` holds "Interrupted").

`app/ui/tests/p13-theme/interrupted-tokens.test.ts`: `interrupted.css` holds no raw colour.
`app/ui/tests/demo/release130-quit-scenes.test.tsx`: both states render; no brand names.

## Gate

`cargo xtask check --fast`; clippy; `cargo xtask windows-check`; targeted tests; `cd app/ui &&
npx vitest run && npx tsc --noEmit`; the hosted run on `ci/p13-f`. Budgets: `QuitDialog` 2 KiB,
`InterruptedLine` 2 KiB; the lane's first-chunk share 250 B.
