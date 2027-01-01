---
id: P12-T02
title: "The sign-in in the core"
plan: plan-12-release-1-2-0
status: done
depends_on: []
test_commit: da8e3be82df2ed2dfd766ac2f36984bce1319983
feat_commit: c8d60310483c31410cab3f31caa15b129c147c79
---

# P12-T02: The sign-in in the core

Lane A, branch `lane/p12-a` from `lane/p12-int`. Spec: Goal 1; Design A1 to A7; Limits; Decisions
2 to 5. Security M1 to M3, UI M7 and core M1, M2, M4, M5 of the 1.1.1 final review.

## Files

- Modify: `app/src-tauri/src/agents/account.rs`; `app/src-tauri/src/extensions/core.rs`
  (`open_login`, the new `logins` field and its constructor line only);
  `app/src-tauri/src/extensions/commands.rs` (`ext_mcp_login` only);
  `app/src-tauri/src/extensions/mcp.rs` (derives on `LoginOpened` only)
- Tests: `app/src-tauri/tests/account_native.rs` (new tests;
  `signed_in_elsewhere_ends_the_waiting_tab`
  changed by the test author), `app/src-tauri/tests/mcp_sign_in.rs` (harness and new tests),
  `app/src-tauri/tests/helpers/account_harness.rs` (additions only)
- Changelog: `changelog.d/sign-in-core-hardening.fixed.md`

## Behaviour

As the spec's A1 to A7 say, word for word. In short:

- A1: `tab_code_with` sets `Tapped::drop_line` before the write (cleared on a failed write); `take`
  drops bytes up to the next `\n`, keeps the `\n`, clears the flag. `sweep` runs at the start of
  `tab_code_with`, `tab_state_with` and `sign_in_terminal_with`. New
  `#[doc(hidden)] pub fn SignInTabs::holds(&self, pty_id: &str, needle: &str) -> bool`.
- A2: the first `signedIn` answer while the tab waits records `(tabs' clock, prompt appearance)`;
  a later `tab_state_during_with` at least 2,000 ms after, by the tabs' clock, writes one Ctrl+C
  if the tab still waits at the same appearance; no status asked for it; the call that sees a new
  appearance drops the record and, the tab still waiting, asks the status itself.
- A3: `SignInTabs::opening: Mutex<()>` held across `live`, `cancel_waiting`, `open_tab_with`.
  `ExtensionsCore::open_login(name, folder, cols, rows, agent, open, live)` answers the live login
  of (name, folder as `login_spec` resolves it) again, holding a new
  `logins: Mutex<HashMap<(String, Option<PathBuf>), LoginOpened>>` across the check, `login_spec`
  and `open` (never `login_help`'s lock: `login_spec` takes it); `ext_mcp_login` calls it.
- A4: `ended` waits for an in-flight poll status and uses its answer only when it reads signed
  in; otherwise one `status_now` runs after it ends, never two at once (F1); a cancel in the wait
  ends the run cancelled.
- A5: `answered` and `signed_in` stamped at the answer.
- A6: the base64 string zeroed after the write; the hub's queued copy noted in the report.
- A7: no change to `extensions/core.rs:615-640`.

## Tests

Rust, with the fake agent and clocks of `tests/helpers/account_harness.rs` (`Lab`, `Clock`,
`Rig`, `tab_at_prompt`, `counted_tab`, `ctrl_cs` in `account_native.rs`). Fake codes look like
`FAKE_CODE_0000#FAKE_STATE_0000`.

In `account_native.rs`:

- `a_tab_code_echo_never_reaches_the_buffer`: the pty's own echo only: steps `prompt`, `read`,
  `print after the echo`, `prompt` (no `echo` step; a `noecho`+`echo` variant would be Unix-only).
  After `rig.code(tab, code)` and the
  echo, `tabs.holds(tab, "FAKE_CODE")` is false at every read; the state later reaches the new
  prompt (the `\n` was kept) and `holds(tab, "after the echo")` was true before the next read.
- `an_exited_tab_refuses_the_code_and_keeps_the_next_line` (was
  `a_failed_tab_write_keeps_the_next_line`): a code written to a tab whose pty has exited is
  refused with "Paste it in the terminal", and a later line is not dropped. The refusal comes
  before the write, so the cleared flag after a failed write on a live tab is not covered (P12-T05
  record).
- `an_ended_tab_closed_unread_is_swept`: a tab ends, is not read; the tabs' manual clock moves
  60,001 ms; a `tab_state_with` for another tab forgets it (`holds` false; its state is
  an error).
- `the_tab_ctrl_c_waits_for_the_drain` (manual tab clock, `counted_tab`): signed in; `during` at
  t: 0 Ctrl+C; at t + 1,999 ms: 0; at t + 2,000 ms: 1; later calls: still 1. The status ran once.
- `the_tab_ctrl_c_needs_the_same_prompt`: signed in at t; the script prints the prompt again before
  t + 2,000; `during` at t + 2,000 writes nothing and asks the status again; `during` 2,000 ms
  after that answer writes 1.
- `two_terminal_sign_ins_at_once_open_one_tab`: two threads behind a `Barrier` call
  `sign_in_terminal_with` for one connection; both get the same `ptyId`; one login run recorded.
- `an_exit_during_a_status_runs_no_second_status`: `status_sleep(1_000)`; the manual clock at
  5,000 starts the poll; the login exits 0 while that status runs; at most one `STATUS` run alive
  at any time (each run's `at` after the previous one's `end`); outcome `done` when it read
  signed in.
- `a_cancel_while_waiting_for_the_status_is_cancelled`: as above, cancel during the wait; the
  phase is `failed` with the cancelled text, the status process gone.
- `the_drain_counts_from_the_answer`: `status_sleep(1_000)`; the clock set to 5,000 starts the
  poll, then to 6,500 while it runs; the status answers signed in; at 8,400 the login is alive;
  at 8,600 it is stopped and the run `done`.
- `the_next_status_comes_after_the_answer`: as above signed out; no new status at 11,400; one at
  11,600.
- `a_signed_out_answer_read_before_the_login_wrote_asks_once_more` (F1): the status reads the
  credentials before the login writes them and the login exits 0 during it: exactly one more
  status runs after the stale one, the run is `done`, never two statuses at once.
- `the_first_poll_comes_after_the_pre_run_answer`: a pre-run status that answers late: no poll
  before `ACCOUNT_STATUS_POLL_MS` after that answer, one just after it.

Also: grep `account_native.rs` for clock moves during a poll status (A5 stamps at the answer) and
name any test whose expectation shifts; change it only as A5 requires, or report it.

Changed: `signed_in_elsewhere_ends_the_waiting_tab` calls `during` every 700 ms (up to `WAIT`)
instead of waiting once, so the drained Ctrl+C lands; its other assertions stay.

In `mcp_sign_in.rs` (the `HelpRunner` gains a one-shot failure: a runner error, or exit 1):

- `a_failed_help_is_asked_again` (both failures): the first sign-in is `via: agent`, the second
  `via: login`, two help runs recorded. Green on arrival (a guard).
- `a_second_server_sign_in_gets_the_live_tab`: `open_login` twice with `live` true: `open` called
  once, both answers equal; `live` false: a second `open`.
- `two_server_sign_ins_at_once_open_one_tab`: two threads behind a `Barrier`, `open` sleeps
  500 ms: one call to `open`, one `ptyId`.
- `server_tabs_are_per_name_and_folder`: another name or folder opens its own.

## Gate

`cargo xtask check --fast`; `cargo clippy --workspace --all-targets -- -D warnings`;
`cargo test -p peroun --test account_native --test mcp_sign_in`; `cargo xtask windows-check`. Before
the merge into `lane/p12-int`, the controller pushes `ci/p12-a` and the hosted runners (Windows
among them) run the account and MCP tests; again at P12-T05.

Known limits for the report: the hub's queued write copy, its `backlog` until the tab view
attaches (`pty.rs:144,371-372`), and a Windows console repaint re-sending the echoed line.
