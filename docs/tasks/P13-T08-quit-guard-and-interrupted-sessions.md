---
id: P13-T08
title: "The quit guard and interrupted sessions"
plan: plan-13-release-1-3-0
status: planned
depends_on: [P13-T02]
test_commit: null
feat_commit: null
---

# P13-T08: The quit guard and interrupted sessions

Lane F, branch `lane/p13-f` from `lane/p13-int` after P13-T02's merge. Spec Q1, Q2; Limits;
Decisions 11, 12. Features R1 and R2 of the research.

## Files

- Modify: `app/src-tauri/src/editor/guard.rs` (`sessions` beside `dirty`; the hold reads the
  activity store when `quit_guard` is on), `app/src-tauri/src/interrupted.rs` (the stub becomes
  the record), `app/ui/src/workspace/edits.ts` (the quit flow: unsaved first, then sessions),
  new `workspace/QuitDialog.tsx` (lazy), `chat/InterruptedLine.tsx` + new
  `chat/interrupted.css`, `workspace/interruptedMarks.tsx`, `workspace/settings13/
  QuitGuardRow.tsx`, `demo/release130Quit.ts`
- Changelog: `changelog.d/quit-and-interrupted.added.md`

## Behaviour

- **Q1 core.** `GuardState::should_hold` is true when (`dirty` > 0 or, with `quit_guard` on, the
  activity report's working + waiting + continues > 0) and nothing was confirmed. The quit event
  carries `{ dirty, sessions: SessionRef[] }`. `editor_exit` confirms as today. A shutdown or
  logout (`ExitRequested` with no user request: on macOS the terminate reason, on Windows
  `WM_QUERYENDSESSION`, on Linux the session end) is never held.
- **Q1 window.** On the quit event: the unsaved-files dialog first when `dirty` > 0 (its "Keep
  editing" ends the flow); then, when sessions are listed, `QuitDialog`: `role="alertdialog"`
  titled by the question (spec words), the names as a list, at most 5 then "and N more",
  "Keep working" focused and the default (Enter, Escape), "Quit" calls `editorExit`.
- **Q1 row.** "Ask before quitting while sessions work", writing `quitGuard`.
- **Q2 core.** `on_turn`: `→ running` writes the record (key, agent id, agent session id, folder,
  profile id, start time in ms, `quit: false`) to `<data>/interrupted.json` by a temporary file
  and rename, off the host's lock; `→ ready` or `→ closed` removes it (`waiting` keeps it: the
  turn is not over). `mark_quit` sets
  `quit: true` on every record and writes once. `load` drops records older than 24 h and an
  unreadable file (renamed `interrupted.json.bad`). The file holds no message text.
- **Q2 window.** `InterruptedLine` asks `interruptedList()` once per window (shared); for its
  session key it shows the spec's line and buttons in a `role="status"` region; "Resume" runs the
  tab's existing resume; "Resume and continue" resumes and, when the box is empty, calls
  `onFill("Continue where you stopped.")` (the text selected; a draft in the box stays);
  "Dismiss" calls `interruptedDismiss`; all three remove the
  line and the row's mark. A session whose agent lacks resume: "Resume" and "Resume and continue"
  disabled with the tooltip.
- **Mark.** `InterruptedMark` shows "Interrupted" (a small label, its text the name) on the row.
- **Demo** scenes `p13-quit-dialog` (two working, one waiting) and `p13-interrupted` (a chat
  tab with the line, the row marked).

## Tests

`app/src-tauri/tests/quit_guard.rs`: `should_hold` for each case: dirty only; sessions only;
sessions with `quit_guard` off (no hold); confirmed (no hold); `reset` clears;
`a_session_end_request_is_not_held` (the guard's pure decision function with the end-session
flag).
`app/src-tauri/tests/interrupted.rs` (a temporary data folder, an injected clock):

- `a_running_turn_is_recorded_without_text`: the file's JSON has exactly the seven keys.
- `the_end_of_a_turn_removes_it` (`→ ready` and `→ closed`); `waiting_keeps_the_record`
  (`running → waiting` leaves it).
- `quit_marks_every_record`; `old_records_are_dropped` (25 h); `a_bad_file_is_set_aside`;
  `the_write_is_atomic` (no partial file after a write that is killed mid-way, simulated by a
  rename that fails: the old file intact); `dismiss_removes_one`.

`app/ui/tests/p13-quit/`:

- `unsaved_then_sessions`: a quit event with both: the unsaved dialog first; "Discard" (its
  existing button) then the sessions dialog.
- `keep_working_is_the_default` (Enter and Escape keep; `editorExit` not called).
- `quit_quits` (`editorExit` once); `names_are_capped_at_five` (7 sessions: 5 names and "and 2
  more"); `one_session_reads_singular`; `the_row_writes_the_setting`.

`app/ui/tests/p13-interrupted/`:

- `a_quit_record_shows_its_line` ("Interrupted when Peroun quit", three buttons);
  `a_crash_record_says_so` ("Interrupted: Peroun stopped unexpectedly");
  `resume_and_continue_fills_and_never_sends` (the box holds the text, selected; no send call);
  `resume_and_continue_keeps_a_draft` (a box with text: unchanged);
  `dismiss_removes_line_and_mark`; `no_resume_disables_with_reason`;
  `the_list_is_asked_once_per_window`.

`app/ui/tests/demo/release130-quit-scenes.test.tsx`: both states render, no brand names.

## Gate

`cargo xtask check --fast`; clippy; `cargo xtask windows-check`; targeted tests; `cd app/ui &&
npx vitest run && npx tsc --noEmit`. Budgets: `QuitDialog` 2 KiB, `InterruptedLine` 2 KiB; the
lane's first-chunk share 250 B (the mark and the listener).
