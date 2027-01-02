---
id: P12-T03
title: "The sign-in page"
plan: plan-12-release-1-2-0
status: done
depends_on: []
test_commit: 9420a16f4e415e1920c68b07d1a6fdeb46dd1eda
feat_commit: 48eb8bbc4cad61d159b85b7fc848783970dff0f1
---

# P12-T03: The sign-in page

Lane B, branch `lane/p12-b` from `lane/p12-int`. Spec: Goal 2; Design B1 to B5; Limits;
Decision 6. Re-review UI M1 to M3, platform 1 and spec N1 of the 1.1.1 fix wave.

## Files

- Modify: `app/ui/src/profiles/SignInGuide.tsx`, `app/ui/src/profiles/AccountSignIn.tsx`,
  `app/ui/src/workspace/otherFolders.tsx`, `app/ui/src/profiles/signInGuide.css` (only if a rule
  is needed)
- Tests: new `app/ui/tests/p12-sign-in/**`
- Changelog: `changelog.d/sign-in-page-fixes.fixed.md`

## Behaviour

- **B1.** The tab guide ("Finish signing in") always renders one `<p role="status">`, empty at
  mount; it reads "The sign-in in the terminal ended without signing in." exactly while the tab
  ended not signed in and no code was refused. The same element stays mounted throughout.
- **B2.** In the session list, "Other folders: N hidden"'s refused alert ("Peroun could not save
  this change.") is cleared whenever the line is not drawn; a later hide shows the line without
  it.
- **B3.** When a code send rejects, the field "Paste the code" is focused once it enables again,
  and the error shows as its alert. A send that succeeds keeps the focus on the status line.
- **B4.** On the guide's signed-in read, a module-level follow-up takes the tab: it calls
  `accountSignInTabState(ptyId)` every 5,000 ms until an answer has `ended: true`, a call rejects,
  or 60,000 ms have passed since the hand-over (at most 12 calls after the hand-over, the first
  follow-up call at +5,000 ms or once the guide's last call has answered, whichever is later; the
  guide's own two signed-in calls, the `Promise.all` and `last`, are not counted and `last`
  stays), then stops its timer. It
  outlives the guide's unmount; a second hand-over of the same tab is ignored. From that read on,
  "Start again" is disabled.
- **B5.** After a refused code, the refused alert and its "Start again" show, not the run's
  failed message and not the tab's ended line (spec V5 of Plan 11, as built).

## Tests

UI tests under `app/ui/tests/p12-sign-in/`, mocking `../../src/api` as the 1.1.1 tests beside
them do (`app/ui/tests/p11-sign-in/` or the nearest sign-in tests); fake timers for B4; elements
by role and accessible name; fake values only.

- `the_ended_line_region_is_mounted_empty`: render the tab guide; inside the region "Finish
  signing in", a `status` element (`.sign-in-guide-ended`) with no text is present before the tab
  ends.
- `the_ended_line_fills_the_same_region`: the tab state answers `ended: true, code: 1`; the same
  element (identity kept from the first query) now reads the ended line.
- `a_refused_tab_code_shows_only_the_refused_alert` (B5): the tab answers `refused: true` and
  ends with 1: the refused alert shows; the ended line's region is empty.
- `a_refused_run_code_keeps_its_alert_over_failed` (B5): the panel gets `codeRefused` then
  `failed` for the same login: the refused alert and "Start again" stay; no failed message.
- `a_stale_refusal_does_not_come_back`: a refused "Show all" (the stored write throws) shows the
  alert; the hidden sessions are then shown another way (a `storage` event emptying the list);
  hiding one again draws "Other folders: 1 hidden" with no alert.
- `a_failed_send_focuses_the_field`: `accountSignInCode` rejects with a fake message: the field
  "Paste the code" has the focus and the message is its alert.
- `a_sent_code_keeps_the_status_focus`: it resolves: the focus is on the status line.
- `the_follow_up_asks_until_the_tab_ends`: status signed in at once, tab state not ended: the
  guide closes; at 5,000 ms steps the follow-up calls `accountSignInTabState` again; once an
  answer has `ended: true` no further call comes in 20 s.
- `the_follow_up_stops_after_a_minute`: the tab never ends: after the hand-over, at most 12 calls
  (the first follow-up call at +5,000 ms or once the guide's last call has answered, whichever is
  later; the guide's two signed-in calls not counted) within 65,000 ms, none after.
- `the_follow_up_stops_on_a_rejection`: a call rejects: no further call.
- `the_follow_up_outlives_the_guide`: the guide unmounts after the hand-over; the calls go on.
- `one_follow_up_per_tab`: two hand-overs of one `ptyId` give one call per step.
- `start_again_is_disabled_once_signed_in`: during the signed-in read's last call, "Start again"
  is disabled.

## Gate

`cargo xtask check --fast`; `cd app/ui && npx vitest run && npx tsc --noEmit`. Budgets
`SignInGuide` 3 KiB, `AccountSignIn` 4 KiB, `otherFolders` 3 KiB kept; first chunk +0 B.
