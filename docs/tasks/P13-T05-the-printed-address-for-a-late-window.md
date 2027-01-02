---
id: P13-T05
title: "The printed sign-in address for a late window"
plan: plan-13-release-1-3-0
status: done
depends_on: [P13-T02, P13-T07]
test_commit: f9d3d84aba2b416e37f1b8cfed0f9e230d05acdc
feat_commit: d5e1ead86d7bf348a8304e79c4810e1f48d9a76c
---

# P13-T05: The printed sign-in address for a late window

Lane C, branch `lane/p13-c` from `lane/p13-int` after the merges of P13-T02 and P13-T07. Spec A6
(item 11, 1.1.1's UI M5, the native login run); DR-C-C1. Account connections for other agents
(item 5) left this plan by ruling R8; P11-T10 keeps them for a later plan. Runs on the hosted
runners (`ci/p13-c`) before its merge.

The terminal tab's path already answers its address (`SignInTabState.address`, `signin.rs:108-114`,
read by `SignInGuide.tsx`); this task leaves it as it is.

## Files

- Modify: `app/src-tauri/src/agents/account.rs` (the kept url and `account_sign_in_url`'s body,
  stubbed by P13-T02), `app/ui/src/profiles/AccountSignIn.tsx` (asks it on mount)
- Changelog: `changelog.d/sign-in-address-late.fixed.md`

## Behaviour

- The core keeps, per native login run (`login_id`), the last url its `account-sign-in` event
  carried, in memory only (never written or logged), only when it passes `good_address` (https,
  `ADDRESS_MAX`, no format characters). It is cleared when the run ends, is cancelled
  (`account_sign_in_cancel`) or its connection is deleted.
- `account_sign_in_url(login_id) -> Option<String>` answers it (`None` for an unknown or ended
  run).
- `AccountSignIn.tsx`: when the part mounts or joins a run with `phase.id` set and `phase.url`
  null, it calls `accountSignInUrl(id)` once and shows the answer as the part that saw the event
  does (`target={{ loginId, printed: url }}`), Copy and open unchanged. A later live event wins.

## Tests

`app/src-tauri/tests/account_native.rs`, new tests beside its `Rig`, with its own
`ADDRESS` constant (the harness's fake prints it):

- `a_joined_run_gets_the_url`: after the run printed, `account_sign_in_url(id)` answers
  `ADDRESS`; a second caller gets the same.
- `the_url_is_gone_after_the_run`: after the run ends: `None`.
- `the_url_is_gone_after_a_cancel`: `account_sign_in_cancel(id)`, then `None`.
- `a_bad_url_is_not_kept`: the fake prints `http://…`, one over `ADDRESS_MAX`, one with a format
  character: each `None`.
- `an_unknown_run_answers_none`.

`app/ui/tests/p13-sign-in/late-address.test.tsx` (`../../src/api` mocked as
`tests/p11-sign-in/` does, `accountSignInUrl` among them):

- `a_late_code_part_shows_the_url`: a part mounted on a running login with no event seen: it
  calls `accountSignInUrl` once and shows the url and its Copy button.
- `no_url_keeps_the_waiting_line`: `accountSignInUrl` answers `null`.
- `a_live_event_wins`: an `account-sign-in` event with another url after the answer: that url.
- `the_tab_guide_is_unchanged`: the terminal guide still shows `SignInTabState.address`.

## Gate

`cargo xtask check --fast`; clippy; `cargo xtask windows-check`; targeted cargo tests; `cd
app/ui && npx vitest run && npx tsc --noEmit`; the hosted run on `ci/p13-c`.
