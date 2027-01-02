---
id: P14-T09
title: "The agents' own sign-in in the core"
plan: plan-14-release-1-3-1
status: todo
depends_on: [P14-T02]
test_commit: null
feat_commit: null
---

# P14-T09: The agents' own sign-in in the core

Lane F, branch `lane/p14-f` from `lane/p14-int` after P14-T02's merge. Spec O1 to O3 and O6's
own-sign-in layer, from the owner's rulings R6 and R7. Runs on the hosted runners (`ci/p14-f`)
before its merge, Windows among them.

## Files

- Modify: `app/src-tauri/src/agents/own_sign_in.rs` (the stubs' bodies),
  `crates/peroun-agents/src/own.rs` (`own_sign_in`'s table of the five rows)
- Changelog: `changelog.d/agents-own-sign-in.added.md`

## Behaviour

- **The table** (O1): `own_sign_in` answers the five rows exactly as the spec's table, `why` word
  for word; `codex-acp`, `kimi` and unknown ids answer `None`. No entry names HOME, USERPROFILE
  or an `XDG_*` variable, and none carries a variable at all.
- **The listing** (O3): `account_rows_with` lists every row of the table in order; `kind` from
  `connection_on`; `ready` when a kind, the program (the row's lookup, or the chosen program in
  the agent settings) and any companion (P14-T02's `companion`) are found; `missing` the
  companion's command; `unavailable` "Not installed" or A3's system line; `why`, `step`,
  `signOut` as the spec. `agents_account_rows` calls it with the login path and this system.
- **The tab** (O2): `own_tab_parts` answers `terminal_command`'s program and arguments for the
  row's program or companion with `sign_in` (the row's own arguments never added), no variable,
  with the Windows rule; `agents_own_sign_in` takes the launch from `consented_launch`, asks as
  `open_signed_in` does, and opens the tab (cwd the owner's home, title "Sign in: <command>",
  `Runs::Agent`). Every refusal of O2, word for word.
- **Nothing of the agent's is handled**: no file of the agent's is read, written or removed; no
  status run, no sign-out run from this lane.

## Tests

Fake programs only (scripts in a temporary folder that write their arguments and environment to
a file beside them, then exit 0); a temporary home; never a real agent program.

`crates/peroun-agents/tests/own_specs.rs`: `five_rows_carry_their_own_sign_in` (the spec's
table, field by field); `folder_rows_carry_none`; `no_entry_names_home_or_a_variable`;
`every_row_has_exactly_one_kind_or_none` (`connection_on` on Linux, macOS, Windows).
`app/src-tauri/tests/agent_rows_listing.rs`: `every_row_is_listed_in_order`;
`a_missing_program_is_not_installed`; `a_missing_companion_is_named`; `folder_rows_say_why`;
`own_rows_carry_step_and_sign_out`; `a_folder_row_off_its_systems_is_unavailable`.
`app/src-tauri/tests/agent_own_sign_in.rs`: `the_tab_runs_the_documented_command`;
`the_companion_signs_in_for_vibe_acp`; `the_tab_runs_in_the_owner_s_setup` (spec O6: no
connection variable and no profile folder in the `PtySpec` while a folder-connection session is
live); `a_folder_row_is_refused`; `a_missing_program_is_refused`;
`a_missing_companion_is_refused`; `the_question_is_asked_first` (a refusing consent opens no
tab); `windows_runs_a_cmd_through_cmd_exe` (`cfg(windows)`, hosted).

## Gate

`cargo xtask check --fast`; clippy; `cargo xtask windows-check`; targeted cargo tests; the
hosted run on `ci/p14-f`.
