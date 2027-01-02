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
P11-T10). Runs on the hosted runners (`ci/p14-a`) before its merge; on Windows every test
asserts the refusal.

## Files

- Modify: `app/src-tauri/src/agents/agent_account.rs` (the stubs' bodies),
  `app/src-tauri/src/agents/account.rs` (the dispatched paths, the tab's agent address, delete's
  disposal), `app/src-tauri/src/profiles.rs` (the kind's rules), `app/src-tauri/src/agents/
  signin.rs` (the refusal for a session on a connection), `app/src-tauri/src/agent/commands.rs`
  (`start_request`'s connection part), `crates/peroun-agents/src/{rows.rs,table.rs}` (the two
  specs, `codex-acp`'s hint)
- Changelog: `changelog.d/agent-connections-core.added.md`

## Behaviour

- **Rows** (A2): `codex-acp` and `kimi` carry the spec's table exactly; `clear_env` as S17
  section 4, `KIMI_MODEL_*` a prefix. `account_on(row, os)` answers them on Linux and macOS only.
- **Kind** (A3): `save` refuses an unknown agent or one with no spec for this system;
  `settings_for_start`, `config_dir_for`, `account_roots` leave the kind out; `set_default_id`
  refuses it ("This connection is for another agent"), `default_on_sign_in` skips it;
  `agent_account(id)` answers the row id and the folder (`private_dir`).
- **Environment** (A4): `connection_env` as the spec; `command_env` = the owner's environment
  without nested session variables, `unset` names and prefixed names, then `set`; `tab_env` =
  `set` plus each `unset` name and each owner name matching a prefix as `""`.
- **Fixed config** (A4): written before every status, sign-in, sign-out and run; refused when the
  file is a link or over 64 KiB; the key's line replaced before the first `[` header, else put
  first; 0600.
- **Status** (A2): a fresh folder (missing, or only the fixed file) reads signed out with no
  run; else `status.args` with `command_env`, 30 s, read by `read_answer` (signed-in, then
  signed-out, else unknown; cleaned lines).
- **Sign-in** (A5): choices empty, `account_sign_in` refused ("This agent signs in in a
  terminal"); the terminal opens `program` + `sign_in` with `tab_env` and the owner's home as cwd,
  refused when the status reads signed in; the tab's address is the last `https` token passing
  `good_address` (trailing `.`, `,`, `)` dropped); no code is written to the tab.
- **Companion** (A8): the status, sign-in and sign-out run `program` through P14-T02's real
  `companion`. The row listing (`agents_account_rows`) is lane F's (P14-T09, spec O3).
- **Sign-out and delete** (A6): `Args` with `command_env`, 30 s, exit 0 is done; `ClearFolder`
  removes the folder's entries for good, link-safe; delete asks, signs out (a failure keeps the
  folder and the connection), then removes the folder for good (`own_entry`, a link as the
  link), never the Trash; with no program found, the second question, then removal for good;
  `ClearFolder` rows: one question.
- **Side by side** (spec O6, R6's acceptance): sessions of the default agent on a connection,
  `codex-acp` on a folder connection, `copilot` and `gemini` on "Use my settings" start and stay
  live at once; each `session/start` carries only its own connection's environment.
- **Runs** (A7): `start_request` with `agent_id` and a `profile_id` of the kind checks the agent
  and the system, writes the fixed config and passes `connection_env` to `start_agent`; "Use my
  settings" passes `None`. `signin.rs` refuses the ACP and terminal sign-in for a session whose
  `session_profile` is an agent connection ("Sign in to this connection in Settings, under
  Connections").

## Tests

Fake programs: scripts under a temporary folder that print the probe's synthetic answers and
write their whole environment to a file beside them; a temporary home; never a real agent.

`app/src-tauri/tests/agent_account_env.rs`: `every_call_gets_the_connection_env` (status,
sign-in tab's `PtySpec`, sign-out, a run's `agent_params`: the folder variable set; each
`clear_env` name, seeded `FAKE-…`, absent or empty; a `KIMI_MODEL_FAKE` seeded name empty);
`nested_session_variables_never_pass`; `the_fixed_config_is_written_first`;
`a_linked_config_is_refused`; `only_the_key_changes` (other lines kept, the key moved before the
first table); `the_config_is_private` (0600, Unix).
`app/src-tauri/tests/agent_account_status.rs`: `a_fresh_folder_is_signed_out_without_a_run`;
`codex_answers_read_by_exit_and_line` (0 signed in; 1 with "Not logged in" signed out; 1
otherwise unknown); `kimi_answers_read_by_line`; `escapes_and_cr_are_cleaned`;
`a_slow_status_is_unknown` (past 30 s, a manual clock).
`app/src-tauri/tests/agent_account_sign_in.rs`: `no_choices_and_no_hidden_run`;
`the_tab_runs_the_companion_with_sign_in`; `a_signed_in_connection_is_not_signed_in_again`;
`the_address_is_the_last_good_https_token` (`kimi`'s line with its code, `codex`'s line alone, an
`http://` token ignored, a trailing `.` dropped); `the_status_runs_the_companion`.
`app/src-tauri/tests/agent_account_delete.rs`: `a_failed_sign_out_keeps_the_folder`;
`delete_removes_the_folder_for_good`; `a_link_in_the_folder_s_place_is_removed_as_a_link` (its
target survives); `clear_folder_sign_out_keeps_the_connection`;
`clear_folder_removes_a_link_inside_as_the_link`; `no_program_asks_twice_then_removes`;
`the_default_agent_s_logout_never_runs`.
`app/src-tauri/tests/agent_account_runs.rs`: `a_run_on_a_connection_gets_its_env`;
`a_connection_of_another_agent_is_refused`; `use_my_settings_passes_no_env`;
`a_session_on_a_connection_refuses_the_agent_s_own_sign_in`; `the_default_is_never_the_kind`;
`windows_refuses_the_kind` (`cfg(windows)`, hosted).
`app/src-tauri/tests/agents_side_by_side.rs` (spec O6, core layer): `AgentHost` with a fake
sidecar that records each `session/start`, fake row programs in a temporary folder, a temporary
home and profile store: `four_starts_are_live_together` (the default agent on a subscription
connection, `codex-acp` on a folder connection, `copilot` and `gemini` on "Use my settings");
`only_the_folder_connection_carries_env` (`codex-acp`'s `env`, `unset`, `unsetPrefixes`; none
of the three keys for `copilot` and `gemini`; `configDir` and no `env` for the default agent);
`each_session_keeps_its_own_profile` (`session_profile`);
`two_folder_connections_carry_two_folders`.
`crates/peroun-agents/tests/account_specs.rs`: `two_rows_carry_specs` (the spec's table, field
by field); `the_five_others_carry_none`; `no_spec_names_home_or_xdg` (HOME, USERPROFILE,
`XDG_*` never `home_var` or in `clear_env`).

## Gate

`cargo xtask check --fast`; clippy; `cargo xtask windows-check`; targeted cargo tests; the
hosted run on `ci/p14-a`.
