---
id: P13-T05
title: "The printed sign-in address for a late window"
plan: plan-13-release-1-3-0
status: planned
depends_on: [P13-T02, P13-T07]
test_commit: null
feat_commit: null
---

# P13-T05: The printed sign-in address for a late window

Lane C, branch `lane/p13-c` from `lane/p13-int` after the merges of P13-T02 and P13-T07. Spec A6
(item 11, 1.1.1's UI M5). Account connections for other agents (item 5) left this plan by ruling
R8 (spec, Not in this plan); P11-T10 keeps them for a later plan. Runs on the hosted runners
(`ci/p13-c`) before its merge.

## Files

- Modify: `app/src-tauri/src/agents/account.rs` (the kept address),
  `app/ui/src/profiles/AccountSignIn.tsx` (the code part reads it on mount)
- Changelog: `changelog.d/sign-in-address-late.fixed.md`

## Behaviour

- The core keeps the last sign-in address the default agent's run printed, in memory only (never
  written or logged), after it passes `good_address` (https, `ADDRESS_MAX`, no format
  characters). `account_sign_in_tab_state` answers it as `address` (the field P13-T02 added);
  it is `None` before the print, after the run ends and after the connection is deleted.
- A code part that mounts after the address was printed (a second window, a reopened panel)
  shows it as the part that saw the print does, with its Copy and open buttons unchanged.

## Tests

`app/src-tauri/tests/account_native.rs`, new tests beside its `Rig` (the fake agent of
`tests/helpers/account_harness.rs` printing `https://sign-in.invalid/fake`):

- `a_late_state_call_gets_the_address`: after the print, `account_sign_in_tab_state` answers it.
- `the_address_is_gone_after_the_run`: after the run ends, `None`.
- `the_address_is_gone_after_delete`: delete the connection: `None`.
- `a_bad_address_is_not_kept`: `http://…`, one over `ADDRESS_MAX`, one with a format character:
  each `None`.

`app/ui/tests/p13-sign-in/late-address.test.tsx` (`../../src/api` mocked as
`tests/p11-sign-in/` does): `a_late_code_part_shows_the_address` (the mocked tab state holds
`address` at mount: the address text and its Copy button); `no_address_shows_the_waiting_line`.

## Gate

`cargo xtask check --fast`; clippy; `cargo xtask windows-check`; targeted cargo tests; `cd
app/ui && npx vitest run && npx tsc --noEmit`; the hosted run on `ci/p13-c`.
