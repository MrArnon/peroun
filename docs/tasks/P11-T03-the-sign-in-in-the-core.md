---
id: P11-T03
title: "The sign-in in the core"
plan: plan-11-release-1-1-1
status: todo
depends_on: [P11-T02]
test_commit: null
feat_commit: null
---

# P11-T03: The sign-in in the core

Lane A. Spec: Goals 1 to 6; Sections 1 to 4; Limits; Decisions 2 to 8, 11, 12; the Amendments
from P11-S1 (their rulings hold over this file). The owner's sign-in stayed at the agent's paste
prompt in a terminal and the connection read "Unknown", because 1.1.0 knew one agent version
only (spec, R1).

## Files

- Modify: `app/src-tauri/src/agents/account.rs`, `app/src-tauri/src/agents/signin.rs`
  (`TerminalOpened` only)
- Tests: new `app/src-tauri/tests/account_native.rs`; `app/src-tauri/tests/helpers/
  {fake_agent_login,account_harness}.rs` (the fake program learns the help texts, the status
  answers over time, the paste prompt of each probed version and the code's echo, from
  `fixtures/release-1-1-1/account/`); 1.1.0's `app/src-tauri/tests/{account_sign_in,
  account_connections}.rs` updated where they pin the version list, the silence fallback or the
  ruled status (each named in the report); deletes `app/src-tauri/tests/stubs_11_a.rs`
- Changelog: `changelog.d/sign-in-any-version.fixed.md`

## Behaviour

- **The route by the help** (`offers_with`): `<agent> auth --help` and `<agent> auth login --help`,
  each `ACCOUNT_HELP_MS` with output capped at `ACCOUNT_OUTPUT_MAX`, matched by P11-S1's words;
  cached per program path and modification time for the app's life. `login` and `status` listed:
  the hidden run; the choices are the listed options among the three 1.1.0 knows, in that order
  (none or one listed: no choice step, the plain login). Otherwise `account_sign_in_choices`
  answers none and `account_sign_in_terminal` opens the agent itself (`login: false`) for `/login`.
  `RULED_VERSIONS`, `deps.ruled()` and `ACCOUNT_RECOGNISE_MS` go; `AccountDeps.version` is kept
  and no longer read.
- **The status** (`status_with`): only when `status` is offered; `auth status` (with `--json`
  where the help lists it), 30 s, read as JSON by `loggedIn` and, for the kind, P11-S1's
  `authMethod` and `subscriptionType` values; anything else `unknown`.
- **A fresh account connection runs nothing** (Goal 6): for an account connection whose folder is
  missing or empty, `status_with` answers `signedOut` with no program run, and no help is asked for
  it until "Sign in…".
- **The hidden run** (`sign_in_announced`): as 1.1.0 (one run per connection, its own process
  group, the environment and folder rules, the output in memory, capped and dropped) without the
  silence fallback; in pipes or a pty as P11-S1 rules. While it waits, `status_with` every
  `ACCOUNT_STATUS_POLL_MS` on the deps' clock: the first `signedIn` stops the run's process group
  and emits `done`; an exit 0 then `signedIn` is `done`; another exit is `failed` with the last
  line; `ACCOUNT_SIGN_IN_MS` is `failed` "Signing in took too long". The printed address is
  emitted once as `url` (the code page, as before); Peroun's opener is called only where P11-S1
  rules the agent could not open the page.
- **The paste prompt waits**: a settled unfinished line matching P11-S1's pattern keeps the run
  waiting; any other settled unfinished line stops the run and opens the terminal (`fallback`), as
  1.1.0.
- **A code** (`account_sign_in_code`): `check_code` first (trimmed; 1 to `ACCOUNT_CODE_MAX`
  characters; no space, control or format character inside; else "This does not look like a
  sign-in code"); then written once, with the line end P11-S1 rules for pipes or a pty, into that
  run's input; an unknown or ended `loginId` is refused. After a code, P11-S1's signs of a refused
  code (a new paste prompt, or an exit other than 0) emit `codeRefused`, and the run keeps waiting
  where the agent does. The code is never kept after the write, logged, put in an event, or in the
  run's kept output.
- **A tab code** (`account_sign_in_tab_code`): the same check, then written into the pty only when
  its id is a sign-in tab this module opened (`account_sign_in_terminal` and the fallback record
  it) and `PtyHub::has` it; any other pty is refused, and an ended tab's id is forgotten.
- **"Open again"**: the page calls `account_sign_in_cancel` then `account_sign_in` with the same
  choice; the core needs only that a cancelled run ends before the next registers (1.1.0's one run
  per connection), so the second call answers a new `loginId`.
- **Item 3's fix**: as P11-S1's E3 ruling names it, if it lands in the core.

## Interfaces

The spec's Interfaces (Rust): the constants, `Offers`, `offers_with`, `check_code`, the two
commands, `SignInPhase::CodeRefused`, `TerminalOpened.login`.

## Tests

Rust, `app/src-tauri/tests/account_native.rs`, each with the fake program under the isolation
helper's temporary home, a recording opener and an injected clock:

- `the_help_decides_the_route`: each probed version's help gives the hidden run; a program whose
  help lacks `auth` gives no choices and a terminal with `login: false`.
- `versions_are_not_listed`: two fake versions with different `--version` lines and the same help
  both sign in.
- `no_login_in_help_goes_to_the_terminal`, `choices_follow_the_login_help` (three, one, none).
- `the_help_is_cached_per_program`: one help run for two sign-ins; a new modification time asks
  again.
- `status_reads_logged_in_on_any_version`, `status_kind_from_its_fields`,
  `unreadable_status_is_unknown` (text, no `loggedIn`, a time-out at 30 s on the clock).
- `a_waiting_run_ends_when_the_status_says_signed_in`: the fake keeps waiting at its prompt; the
  status turns signed in at 12 s; `done` at the 15 s poll and the run's group stopped.
- `exit_zero_and_signed_in_is_done`; `silence_never_falls_back` (nothing printed for 9 minutes on
  the clock, then signed in).
- `the_paste_prompt_waits` (each version's words), `an_unknown_question_falls_back`.
- `a_code_reaches_the_input_once`: the fake records its input; exactly the code and one line end.
- `a_code_is_checked_first`: 512 and 513 characters, an inner space, a control and a format
  character, empty after trimming; none reaches the fake.
- `a_code_is_never_logged_or_sent_as_an_event`: the log and every emitted event hold no part of
  the code.
- `a_refused_code_reads_code_refused` (the fake prompts again; the fake exits 1).
- `tab_codes_only_reach_live_sign_in_tabs`: the core's own sign-in tab takes it; another pty, an
  unknown id and an ended tab are refused.
- `open_again_starts_a_new_run`: cancel then sign in answers a new id; the first run's group is
  stopped; the opener is never called with the printed address.
- `a_fresh_account_connection_runs_nothing`: a missing and an empty folder answer `signedOut`
  with the fake never started; after the fake wrote a file, the status runs.
- `a_terminal_without_a_login_runs_the_agent`: the tab's program and arguments.
- The test P11-S1's E3 ruling names for item 3's cause, if the fix is the core's.

These and 1.1.0's two account test files run on the hosted macOS, Windows and Linux runners.

## Steps

- [ ] Test author (blind): the tests above; they fail; `test(P11-T03)` (deleting `stubs_11_a.rs`).
- [ ] Implementer until green; `cargo xtask check --fast`, clippy, `cargo xtask windows-check`;
  the hosted runners' results; `feat(P11-T03)`.
- [ ] Reviewer: spec compliance, the test diff empty, no code or sign-in output logged or kept,
  the gate.
