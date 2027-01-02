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
own-sign-in layer, from the owner's rulings R6 and R7, as the design review's DR1, DR3, DR8, DR-S-M1
and DR-F Minor 4 change them. The folder rows' specs are P14-T02's data in `rows.rs`. Runs on the
hosted runners (`ci/p14-f`) before its merge, Windows among them.

## Files

- Modify: `app/src-tauri/src/agents/own_sign_in.rs` (the stubs' bodies),
  `crates/peroun-agents/src/own.rs` (`own_sign_in`'s table: the five rows, and `codex-acp` and
  `kimi` as DR1)
- Changelog: `changelog.d/agents-own-sign-in.added.md`

## Behaviour

- **The table** (O1, DR1): `own_sign_in` answers the five rows exactly as O1's table and `codex-acp`
  and `kimi` exactly as DR1's, `why` word for word; unknown ids answer `None`. So `connection_on`
  gives `codex-acp` and `kimi` `Folder` on Linux and macOS and `Own` on Windows. No entry names
  HOME, USERPROFILE or an `XDG_*` variable, and none carries a variable at all.
- **The listing** (O3): `account_rows_with` lists every row of the table in order; `kind` from
  `connection_on`; `ready` when a kind, the program (the row's lookup, or the chosen program in the
  agent settings) and any companion (P14-T02's `companion`) are found; `missing` the companion's
  command; `unavailable` "Not installed", or A3's system line for a row with neither kind (DR1);
  `why`, `step`, `signOut` as the spec. `agents_account_rows` calls it with the login path and this
  system.
- **The tab** (O2, DR3, DR8, DR-S-M1, DR-F Minor 4): `own_tab_parts` answers `terminal_command`'s
  program and arguments for the row's program or companion with `sign_in` (the row's own arguments
  never added), no variable, with the Windows rule. `own_sign_in_with` resolves the row on the given
  path as `consented_launch_on` does (`agent_consent` asked once); a companion (`vibe` for
  `vibe-acp`, `codex` for `codex-acp` on Windows) is resolved with P14-T02's `companion` and asked
  for with `agent_consent`'s `ensure_consent` by its own path before it runs; then it opens the tab
  through `sign_in_terminal_for_agent_with` (with `tab_consent`) and a built `Launch { agent_id:
  <the row id>, name: <the command>, program: <the resolved path>, args: vec![] }` and
  `AuthMethodRecord { terminal: true, args: sign_in, env: {} }` (today's question and the title
  "Sign in: <command>"; no line of `signin.rs` changes), cwd an
  empty private folder `own-sign-in/` under the app's data folder (`private_dir`), `Runs::Agent`.
  `agents_own_sign_in` passes the app's host and hub, the login path, this system and that folder.
  Every refusal of O2, word for word.
- **Nothing of the agent's is handled**: no file of the agent's is read, written or removed; no
  status run, no sign-out run from this lane.

## Tests

Fake programs only (scripts in a temporary folder that write their arguments and environment to
a file beside them, then exit 0); a temporary home; never a real agent program.

`crates/peroun-agents/tests/own_specs.rs`: `five_rows_carry_their_own_sign_in` (the spec's table,
field by field); `folder_rows_carry_only_their_windows_entry` (DR1's table);
`no_entry_names_home_or_a_variable`; `every_row_has_exactly_one_kind_or_none` (`connection_on` on
Linux, macOS, Windows); `folder_rows_sign_in_their_own_way_on_windows` (DR1's table; `Own` on
Windows). `app/src-tauri/tests/agent_rows_listing.rs`: `every_row_is_listed_in_order`;
`a_missing_program_is_not_installed`; `a_missing_companion_is_named`; `folder_rows_say_why`;
`own_rows_carry_step_and_sign_out`; `a_folder_row_off_its_systems_is_own` (on Windows `codex-acp`
lists as `own` with DR1's `why`). `app/src-tauri/tests/agent_own_sign_in.rs` (through
`own_sign_in_with` with a temporary path and a test `PtyHub` running fake programs; never
`login_path`): `the_tab_runs_the_documented_command`; `the_companion_is_asked_for` (an unconsented
`vibe` asks by its path; a refusal opens no tab); `the_tab_runs_in_an_empty_private_folder`;
`the_companion_signs_in_for_vibe_acp`; `the_tab_runs_in_the_owner_s_setup` (spec O6: no connection
variable and no profile folder in the `PtySpec` while a folder-connection session is live);
`a_folder_row_is_refused`; `a_missing_program_is_refused`; `a_missing_companion_is_refused`;
`the_question_is_asked_first` (a refusing consent opens no tab);
`windows_runs_a_cmd_through_cmd_exe` (`cfg(windows)`, hosted).

## Gate

`cargo xtask check --fast`; clippy; `cargo xtask windows-check`; targeted cargo tests; the
hosted run on `ci/p14-f`.
