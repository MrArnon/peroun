---
id: P14-T03
title: "Agent connections in the core"
plan: plan-14-release-1-3-1
status: todo
depends_on: [P14-T02]
test_commit: null
feat_commit: null
---

# P14-T03: Agent connections in the core

Lane A, branch `lane/p14-a` from `lane/p14-int` after P14-T02's merge. Spec A1 to A8 (item 1,
P11-T10) as the design review's DR2, DR3, DR7, DR9 to DR11, DR29, DR30 and Minors change them; the
chat runs are lane A2's (P14-T10). Runs on the hosted runners (`ci/p14-a`) before its merge; on
Windows every test asserts the refusal.

## Files

- Modify: `app/src-tauri/src/agents/agent_account.rs` (the stubs' bodies),
  `app/src-tauri/src/agents/account.rs` (the dispatched paths, the tab's key and agent address,
  delete's disposal), `app/src-tauri/src/profiles.rs` (the kind's rules). The two specs are
  P14-T02's data in `rows.rs`; `signin.rs` and `commands.rs` are not this lane's.
- Changelog: `changelog.d/agent-connections-core.added.md`

## Behaviour

- **Kind** (A3): `save` refuses an unknown agent or one with no spec for this system;
  `settings_for_start` answers "This connection is for another agent" (DR11), `config_dir_for`
  and `account_roots` leave the kind out; `set_default_id`
  refuses it ("This connection is for another agent"), `default_on_sign_in` skips it;
  `agent_account(id)` answers the row id and the folder (`private_dir`).
- **Environment** (A4): `connection_env` as the spec; `command_env` = the owner's environment
  without nested session variables, `unset` names and prefixed names, then `set`; `tab_env` =
  `set` plus each `unset` name and each owner name matching a prefix as `""`.
- **Fixed config** (A4, DR10, DR29): written before every status, sign-in, sign-out and run; opened
  once with no-follow, a regular file of at most 64 KiB checked and read through that handle; the
  key's line replaced before the first `[` header, else put first; 0600; read back and refused
  ("This connection's settings file could not be made safe") unless DR10's scan passes (headers
  found on the trimmed line; no key with a `\` escape, DR29).
- **Status** (A2, DR3, DR9): a fresh folder (missing, or only the fixed file) reads signed out with
  no run; a folder with DR9's marker reads "Unknown" with "The last sign-out did not finish; sign
  out again." with no run; a program (the row's or the companion) not consented reads "Not checked"
  with no run unless `check` is true, which asks `ensure_consent` first; else `status.args` with
  `command_env`, 30 s, read by `read_answer` (signed-in, then signed-out, else unknown; cleaned
  lines).
- **Sign-in** (A5, DR2, DR3, DR-S-M4): choices empty, `account_sign_in` refused ("This agent
  signs in in a terminal"); the program asks its consent first; the terminal opens `program` +
  `sign_in` with `tab_env` and the owner's home as cwd, refused when the status reads signed in;
  the tab is keyed `agent:<profile id>` with `login` false, so two connections open two tabs and
  the default agent's tab is never reused or cancelled; `tab_code_with` and
  `account_sign_in_code` refuse an `agent:` tab ("This sign-in takes no code here"); the address
  is the **first** `https` token passing `good_address` (trailing `.`, `,`, `)` dropped), kept in
  memory only and forgotten when the tab ends or the connection goes.
- **Companion** (A8, DR3): the status, sign-in and sign-out run `program` through P14-T02's real
  `companion`, only once its resolved path is consented. The row listing (`agents_account_rows`) is
  lane F's (P14-T09, spec O3).
- **Sign-out and delete** (A6, DR7, DR9, DR30, DR-S-M3): first the connection's tab is ended and its
  address forgotten, then a live session on it (`live`) refuses the call ("Close this connection's
  sessions first"); `Args` with `command_env`, 30 s, exit 0 is done; `ClearFolder` writes DR9's
  marker, removes every other entry for good, link-safe, then the marker, and any entry left answers
  "Could not sign out of <name>: <reason>" with the connection kept; delete asks, signs out (a
  failure keeps the folder and the connection), then removes the record, asks `live` once more (a
  session started meanwhile puts the record back and refuses with DR7's line, the folder kept;
  DR30), then removes the folder for good (`own_entry`, a link as the link), never the Trash; with
  no program found, the second question, then removal for good; `ClearFolder` rows: one question. A
  stored connection off its systems: Delete asks the second question, then removes the record and
  the folder for good with no run (on Windows a directory link with `remove_dir`).
- **Runs and side by side** (A7, O6's core layer, DR4): lane A2's (P14-T10).

## Tests

Fake programs: scripts under a temporary folder that print the probe's synthetic answers and
write their whole environment to a file beside them; a temporary home; never a real agent.

`app/src-tauri/tests/agent_account_env.rs`: `every_call_gets_the_connection_env` (status,
sign-in tab's `PtySpec`, sign-out: the folder variable set; each `clear_env` name, seeded
`FAKE-…`, absent or empty; a `KIMI_MODEL_FAKE` seeded name empty);
`nested_session_variables_never_pass`; `the_fixed_config_is_written_first`;
`a_linked_config_is_refused`; `only_the_key_changes` (other lines kept, the key moved before the
first table); `the_config_is_private` (0600, Unix); `a_quoted_or_profiled_key_is_refused` (a
quoted key, a dotted key, the key in a table, a root `profile`, a multi-line string before the
first header, an indented `[profiles.x]` header, a root key written with a `\u` escape: each
refused with DR10's line and nothing run).
`app/src-tauri/tests/agent_account_status.rs`: `a_fresh_folder_is_signed_out_without_a_run`;
`codex_answers_read_by_exit_and_line` (0 signed in; 1 with "Not logged in" signed out; 1
otherwise unknown); `kimi_answers_read_by_line`; `escapes_and_cr_are_cleaned`;
`a_slow_status_is_unknown` (past 30 s, a manual clock); `an_unconsented_companion_never_runs`
("Not checked", nothing run, until `check` and a consenting answer);
`a_marked_folder_reads_unknown_without_a_run`.
`app/src-tauri/tests/agent_account_sign_in.rs`: `no_choices_and_no_hidden_run`;
`the_tab_runs_the_companion_with_sign_in`; `a_signed_in_connection_is_not_signed_in_again`;
`the_address_is_the_first_good_https_token` (`kimi`'s line with its code, `codex`'s line alone,
a help link after it not taken, an `http://` token ignored, a trailing `.` dropped);
`the_status_runs_the_companion`; `two_connections_open_two_tabs` (each `PtySpec` with its own
`CODEX_HOME`); `the_default_agent_s_tab_is_never_reused` (nor cancelled);
`no_code_is_written_to_an_agent_tab`; `the_address_is_forgotten_when_the_tab_ends`.
`app/src-tauri/tests/agent_account_delete.rs`: `a_failed_sign_out_keeps_the_folder`;
`delete_removes_the_folder_for_good`; `a_link_in_the_folder_s_place_is_removed_as_a_link` (its
target survives); `clear_folder_sign_out_keeps_the_connection`;
`clear_folder_removes_a_link_inside_as_the_link`; `no_program_asks_twice_then_removes`;
`the_default_agent_s_logout_never_runs`; `delete_ends_the_tab_and_waits_for_sessions` (a live tab
ended first; a live session refuses with DR7's line, the folder kept);
`a_partial_clear_reports_and_keeps` (an entry that cannot go: the line, the connection and the
marker kept); `off_its_systems_delete_removes_without_a_run`;
`a_session_started_during_delete_puts_the_record_back` (`live` answers no, then yes: the record
back, the folder kept, DR7's line; DR30).

## Gate

`cargo xtask check --fast`; clippy; `cargo xtask windows-check`; targeted cargo tests; the
hosted run on `ci/p14-a`.
