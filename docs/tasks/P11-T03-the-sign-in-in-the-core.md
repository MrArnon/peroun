---
id: P11-T03
title: "The sign-in in the core"
plan: plan-11-release-1-1-1
status: done
depends_on: [P11-T02]
test_commit: b64679e3521cb44f1b2e79ba27de2319aee6469b
feat_commit: 6cbdcfabd8946c47c65c407da71be8e9497cb741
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

The spec's Amendments from the design review (A1 to A3, A7 to A9, A12, A13, A15 to A18, A20,
A27, A28, A32 to A38, A40 to A42, A45, A46, A49, A50) are part of this file.

- **The route by the help** (`offers_with`): `<agent> auth --help` and `<agent> auth login --help`,
  each within `ACCOUNT_HELP_MS` with output capped at `ACCOUNT_OUTPUT_MAX`, matched by P11-S1's
  words, run once per program as the owner: `offers_with` removes `CLAUDE_CONFIG_DIR` and
  `CLAUDE_SECURESTORAGE_CONFIG_DIR` from `deps.env` before its runs, whatever deps it gets. Only a
  help run that exited and was read is cached (per program path and
  modification time, for the app's life); a time-out or a failed start answers `Err`, is not
  cached, and the commands (`account_sign_in_terminal` included) answer "The agent did not
  answer; try again." `login` and `status`
  listed: the hidden run; the choices are the listed options among the three 1.1.0 knows, in that
  order, or, with none listed, the one choice `{ id: PLAIN_CHOICE, label: "Sign in" }`, which runs
  `auth login` with no option. Otherwise `account_sign_in_choices` answers none and
  `account_sign_in_terminal` opens the agent itself (`login: false`) for `/login`.
  `RULED_VERSIONS`, `deps.ruled()` and `ACCOUNT_RECOGNISE_MS` go; `AccountDeps.version` is kept and
  no longer read; `with_deps` runs `--version` once per program and modification time, for the
  record only.
- **The status** (`status_with`): only when `status` is offered; `auth status` (with `--json` where
  the help lists it), 30 s, read as JSON by `loggedIn` and, for the kind, P11-S1's `authMethod` and
  `subscriptionType` values; anything else `unknown`.
- **A fresh account connection runs nothing** (Goal 6): `status_with` (the row's ask,
  `account_auth_status` without `during`) answers `signedOut` with no program run for an account
  connection whose folder is missing or empty. `status_during_with` (the poll, the run's end, and
  `account_auth_status` with `during: true`, the guide's) always runs the status.
- **The hidden run** (`sign_in_announced`): as 1.1.0 (1.1.0's refusal of a connection already
  signed in first; one run per connection; its own process group; the environment and folder
  rules; the output in memory, capped and dropped) without the silence fallback; in pipes or a pty
  as P11-S1 rules (a pty through `peroun-pty`, `\r` as the line end, the code's echo dropped before
  a line is kept, its group and Windows job as the tabs have them). Beside its loop, never two at
  once, `status_with` every `ACCOUNT_STATUS_POLL_MS` after the previous answer, on the deps'
  clock: the first `signedIn` gives the run `ACCOUNT_DONE_DRAIN_MS` to exit, then stops its group,
  and emits `done`; an exit 0 then `signedIn` is `done`; another exit is `failed` with the last
  line; P11-S1 E3's ruled error lines after a hand-back are `failed` while the run still waits;
  `ACCOUNT_SIGN_IN_MS` is `failed` "Signing in took too long". The printed address is emitted once
  as `url` (the code page, as before), with `noBrowser: true` when a line beside it matches P11-S1
  E1's ruled no-browser words (until the ruling names them, never sent). Peroun's opener is never
  called (`open_url` stays an
  unused field).
- **Cancel** (async, off the main thread) stops the run's group and any status run in flight, and
  unregisters it before it answers, within `ACCOUNT_CANCEL_MS` even while a status run hangs;
  `account_sign_in` for the same connection waits up to `ACCOUNT_CANCEL_MS` for a cancelled run to
  end, so "Open again" (cancel, then sign in with the same choice) answers a new `loginId`, and
  after that wait refuses with "The last sign-in is still ending; try again."
- **The paste prompt waits and arms**: a settled unfinished line matching P11-S1's pattern keeps
  the run waiting and arms it for one code; any other settled unfinished line stops the run and
  opens the terminal (`fallback`), as 1.1.0, except after a code was written and until the next
  paste prompt, an exit or `signedIn`: then an unfinished line is the agent's progress, never a
  question. A new appearance of the prompt is the prompt after a line end that follows the last
  write; a repaint or a resize does not re-arm.
- **A code** (`account_sign_in_code`): refused with "The sign-in is not waiting for a code." unless
  the run is armed; `check_code(code, state)` (trimmed; `ACCOUNT_CODE_MIN` to `ACCOUNT_CODE_MAX`
  characters, each printable ASCII `!` to `~`; where P11-S1 confirmed `<code>#<state>`, the part
  after `#` equal to the printed address's `state`, and a run with no printed address read refuses
  every code with "Peroun has not seen this sign-in's address; press Start again."; a code whose
  state differs answers "This code belongs to another sign-in page."; any other failure "This does
  not look like a sign-in code"; if P11-S1 rules no binding is possible, the shape check alone);
  then written once with its line end into that run's input, which disarms it. After a
  code, P11-S1's signs of a refused code (a new paste prompt, or an exit other than 0) emit
  `codeRefused`; a new prompt arms the run again. An unknown or ended `loginId` is refused.
- **The sign-in tabs** (`SignInTabs`, `terminal_spec_with`): every tab this module opens (from
  `account_sign_in_terminal` and from a fallback) is opened through `PtyHub::open_command_tapped`
  and recorded with its `login` flag; its tap keeps a tail of at most `ACCOUNT_OUTPUT_MAX` in
  memory, read through 1.1.0's `Output` (`strip_escapes`, `\r`, `PROMPT_SETTLE`); the tap only
  appends under a short lock and never blocks the pty's reader, and the line holding a code the
  core wrote is dropped. From it and the hub's exit, `tab_state_with(hub, tabs, pty_id)` reads the
  printed address (the line after the agent's "visit"
  line, checked as 1.1.0's `good_address`), whether the settled last line is the paste prompt
  (`atPrompt`), whether a code was refused (`refused`, by the same signs), and the end with its
  code. An ended tab is kept until its state is read once after the end, or
  `ACCOUNT_TAB_KEEP_MS`, then forgotten; an unknown pty answers the error "Not a sign-in tab".
- **A tab code** (`account_sign_in_tab_code`, `tab_code_with`): written only into a recorded
  `login: true` tab whose process runs and which sits at its paste prompt, once per appearance of
  the prompt, after `check_code` with that tab's printed state (no printed address read: refused);
  any other pty or moment is refused with "Paste it in the terminal".
- **Nothing of a code leaks**: no emitted event (any phase, `message` included), no error the code
  commands answer, and no kept line holds any part of it.
- **Item 3's fix**: as P11-S1's E3 ruling names it for the hidden run and the sign-in tab, where it
  lands in the core; a fix in `pty.rs` or `crates/**` is the orchestrator's, made with P11-T02.

## Interfaces

The spec's Interfaces (Rust): the constants, `Offers`, `offers_with`, `check_code`,
`SignInTabs`, `terminal_spec_with`, `tab_code_with`, `tab_state_with`, the three commands,
`SignInPhase::CodeRefused`, `TerminalOpened.login`, and P11-T02's `PtyHub::open_command_tapped`.

## Tests

Rust, `app/src-tauri/tests/account_native.rs`, each with the fake program under the isolation
helper's temporary home, a recording opener and an injected clock:

- `the_help_decides_the_route`: each probed version's help gives the hidden run; a program whose
  help lacks `auth` gives no choices and a terminal with `login: false`.
- `versions_are_not_listed`: two fake versions with different `--version` lines and the same help
  both sign in.
- `no_login_in_help_goes_to_the_terminal`, `choices_follow_the_login_help` (three, one, none).
- `the_help_is_cached_per_program`: one help run for two sign-ins; a new modification time asks
  again. `a_help_time_out_is_asked_again` (not cached; "The agent did not answer; try again.");
  `the_help_limit_holds_at_n_and_n_plus_one` (`ACCOUNT_HELP_MS` on the clock);
  `the_help_runs_as_the_owner` (an account connection's folder stays empty after it).
- `a_help_without_options_offers_the_plain_login` (one choice, `PLAIN_CHOICE`, running `auth login`
  with no option).
- `status_reads_logged_in_on_any_version`, `status_kind_from_its_fields`,
  `unreadable_status_is_unknown` (text, no `loggedIn`, a time-out at 30 s on the clock).
- `a_waiting_run_ends_when_the_status_says_signed_in`: the fake keeps waiting at its prompt; the
  status turns signed in at 12 s; `done` after the next poll, the run's group stopped after
  `ACCOUNT_DONE_DRAIN_MS`. `signed_in_lets_the_run_finish_first` (a fake that exits 0 within the
  drain is never killed). `the_status_runs_during_a_sign_in` (an account connection whose folder
  stays empty: the poll still runs the fake's status). `a_sign_in_starts_only_when_signed_out`.
- `exit_zero_and_signed_in_is_done`; `silence_never_falls_back` (nothing printed for 9 minutes on
  the clock, then signed in).
- `cancel_ends_the_run_while_a_status_hangs` (a fake status that sleeps 60 s; the run ends within
  `ACCOUNT_CANCEL_MS` and its group is gone), `open_again_gets_a_new_id_with_a_status_in_flight`.
- `the_paste_prompt_waits` (each version's words), `an_unknown_question_falls_back`.
- `a_code_reaches_the_input_once`: the fake records its input; exactly the code and one line end.
- `a_code_before_the_prompt_is_refused`, `a_second_code_before_the_next_prompt_is_refused`.
- `a_code_is_checked_first`: 7, 8, 512 and 513 characters, an inner space, a non-ASCII, a control
  and a format character, empty after trimming; none reaches the fake.
- `a_code_bound_to_another_state_is_refused` (where P11-S1 confirmed the shape).
- `a_code_is_never_logged_or_sent_as_an_event`: with a fake that echoes the code in its refusal
  line, no emitted event (`message` included), no error answer and no kept line holds any part of
  it.
- `a_refused_code_reads_code_refused` (the fake prompts again; the fake exits 1).
- `tab_codes_only_reach_live_sign_in_tabs`: the core's own `login: true` tab at its prompt takes
  it; another pty, an unknown id and an ended tab are refused.
- `a_tab_code_is_refused_before_its_prompt` (and a second code before the next prompt),
  `a_tab_code_is_refused_at_an_unknown_question` (a fallback tab whose fake asks something else),
  `a_login_false_tab_takes_no_code`; each answers "Paste it in the terminal".
- `the_tab_state_names_the_printed_address` (and `null` for a bad address, through escapes and
  `\r` redraws), `the_tab_state_reads_a_refused_code` (a new prompt; an exit 1 read after the
  end), `the_tab_state_reads_the_end_and_forgets` (kept until read once, or
  `ACCOUNT_TAB_KEEP_MS`), `an_unknown_pty_is_an_error`, `a_resize_does_not_rearm_the_prompt`,
  `the_tail_drops_the_code_line`.
- `a_code_without_a_seen_address_is_refused` (a run and a tab),
  `a_code_for_another_page_is_named`, `the_progress_after_a_code_is_no_question` (the fake prints
  an unfinished progress line after the code).
- `the_status_during_a_sign_in_always_runs` (`during: true` with an empty folder runs the fake),
  `cancel_stops_a_status_in_flight`, `a_cancelled_run_still_ending_is_named`,
  `no_browser_rides_on_the_url_event` (with the ruled words; never without them),
  `the_terminal_route_says_the_agent_did_not_answer`.
- `open_again_starts_a_new_run`: cancel then sign in answers a new id; the first run's group is
  stopped. `the_opener_is_never_called` (also when the fake says the browser could not open).
- `a_fresh_account_connection_runs_nothing`: asked by the row, a missing and an empty folder
  answer `signedOut` with the fake never started; after the fake wrote a file, the status runs.
- `a_terminal_without_a_login_runs_the_agent`: the tab's program and arguments.
- The tests P11-S1's E3 ruling names for item 3's cause, on the hidden run and on the sign-in tab,
  where the fix is the core's.

These and 1.1.0's two account test files run on the hosted macOS, Windows and Linux runners.

## Amendments from P11-S1

The spec's Amendments from P11-S1 hold over this file where they differ (record
`docs/spikes/s15-release-1-1-1-probe.md`; the fake program's lines and timings in
`fixtures/release-1-1-1/account/`):

- **P1.** The help words: `auth --help` exits 0, its first line matches `^Usage: \S+ auth\b`,
  its `Commands:` lines `^\s+login\b`, `^\s+status\b`, `^\s+logout\b`; `auth login --help`,
  first line `^Usage: \S+ auth login\b`, offers each of `--claudeai`, `--console`, `--sso` that
  starts a line. The help runs with its input closed. `the_help_decides_the_route` uses
  `account/help-2.1.358.txt` … `help-2.1.352.txt`; `account/help-no-auth.txt` gives no route.
- **P2.** `ACCOUNT_HELP_MS` 21,000 ms in `the_help_limit_holds_at_n_and_n_plus_one`.
- **P3.** The paste prompt: a settled unfinished line, escape sequences removed, ending with
  `Paste code here if prompted >` after its trailing white space is trimmed; the tab's address is
  read with OSC 8 and colour codes removed (`account/login-pty.txt`).
- **P4.** The hidden run stays in pipes with its input an open pipe; no pty.
- **P5.** Item 3: one sign-in per connection and the status ending it, on both routes.
  `account_sign_in` with a waiting run for the connection answers that run's `loginId`;
  `account_sign_in_terminal` with a live sign-in tab for the connection answers that tab's
  `TerminalOpened`; the tab route cancels a waiting hidden run of the connection first. When the
  tab state is read (`account_sign_in_tab_state`, which the guide reads every
  `ACCOUNT_STATUS_POLL_MS`) and the status (`status_during_with`) reads `signedIn` while the tab's
  tail still ends at the paste prompt, the core writes Ctrl+C (`\u{3}`) into that tab once. A
  line beginning `Couldn't log in:` is `failed` with that line for a run, and the tab state's
  `refused` after a code, its end otherwise. New tests: `a_second_sign_in_gets_the_waiting_one`,
  `a_second_terminal_sign_in_gets_the_live_tab`, `signed_in_elsewhere_ends_the_waiting_run`,
  `signed_in_elsewhere_ends_the_waiting_tab` (Ctrl+C once, never off the prompt),
  `a_could_not_log_in_line_fails_the_run`, `an_unlisted_version_reads_its_status` (a `--version`
  that never answers changes nothing).
- **P6.** No binding: `check_code` is the shape check alone (8 to 512 printable ASCII after
  trimming, exactly one `#` with a character on each side); "Peroun has not seen this sign-in's
  address" and "This code belongs to another sign-in page." go, with their tests; the tests at 7,
  8, 512 and 513 characters and a non-ASCII character stay, and `a_code_without_its_hash_is_refused`
  joins them.
- **P7.** After a code: `codeRefused` on a line beginning `Couldn't log in:` or an exit other than
  0 (a new prompt too, as before); "Finishing sign-in…" in a pty is the agent's progress (A36), a
  finished line (`account/code-refused.txt`).
- **P8.** `noBrowser` is never sent; the test that pins it stays.
- **P9.** The kind: `authMethod` `api_key` → key; `claude.ai` with `subscriptionType`
  `enterprise` → organization; `claude.ai` otherwise → subscription; else none
  (`account/status-*.json`). `status_kind_from_its_fields` covers each.
- **P10.** The empty-folder rule as A16; a status run in an empty folder writes `.claude.json`,
  which `the_help_runs_as_the_owner` and the row's ask both keep from happening.

## Steps

- [ ] Test author (blind): the tests above; they fail; `test(P11-T03)` (deleting `stubs_11_a.rs`).
- [ ] Implementer until green; `cargo xtask check --fast`, clippy, `cargo xtask windows-check`;
  the hosted runners' results; `feat(P11-T03)`.
- [ ] Reviewer: spec compliance, the test diff empty, a code written only at a prompt and never
  kept or echoed back, the gate.
