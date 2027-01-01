---
id: P13-T05
title: "Account connections for other agents"
plan: plan-13-release-1-3-0
status: planned
depends_on: [P13-S1, P13-T02, P13-T07]
test_commit: null
feat_commit: null
---

# P13-T05: Account connections for other agents

Lane C, branch `lane/p13-c` from `lane/p13-int` after the merges of P13-T02 and P13-T07 and the
spec's "From the probe" amendments. Spec A1–A6 with R5; Decision 9; Amendments DR-S-*.
Supersedes P11-T10. Runs on the hosted runners (`ci/p13-c`) before its merge. Security reviews it
in P13-T11. The agents are those the probe passed, on the systems it passed them; if none, this
task does A6 only and the form is unchanged.

## Files

- Modify: `app/src-tauri/src/profiles.rs` (`ProfileKind::AgentAccount { agent }`, its folder,
  its isolation), `app/src-tauri/src/agents/account.rs` (`connection_env`, status by
  `AccountSpec`, the terminal sign-in and delete for another agent, A6), `app/src-tauri/src/
  agents/signin.rs` (only if the ACP `authenticate` path is used), `crates/peroun-agents/src/
  rows.rs` (`account: Some(..)` for each passed row), `crates/peroun-agents/src/resolve.rs` (the
  connection's environment on a run), `app/ui/src/profiles/**` except `SignInGuide.tsx`
- Changelog: `changelog.d/agent-accounts.added.md`, `changelog.d/sign-in-address-late.fixed.md`

## Behaviour

- **Kind.** `{"type":"agentAccount","agent":"<row id>"}`; a row without an account spec, or
  whose `systems` excludes this system, is refused on save ("This agent has no sign-in Peroun
  can keep apart"). Folder `accounts/<profile id>`, made empty with the default agent's link and
  ownership checks (`TEXT_FOLDER_REFUSED`).
- **One environment** (R5): `connection_env(folder, spec) -> (set: Vec<(String, String)>,
  blank: Vec<String>)`: set `home_var` = the folder and each `fixed_env` pair; blank every
  `clear_env` name. Status, the sign-in tab (built like `tab_env`, `account.rs:739-751`), every
  run under the connection and sign-out use it, nothing else of the owner's.
- **Status.** `StatusProbe::Args(args, marker)`: signed in when the output holds `marker` and the
  exit is 0. `StatusProbe::Files(paths)`: relative paths without `..`, each checked with
  `symlink_metadata` under the folder, signed in when every one is a non-empty regular file (a
  link out of the folder reads not signed in; the files are never opened). "Not signed in" with
  no program run while the folder is empty (Plan 11 §4).
- **Sign-in.** "Sign in…" opens the row's `sign_in` arguments in a terminal tab with
  `connection_env`, and Plan 11's guide.
- **Delete** reuses `delete_with` and `delete_unsigned_with` (`account.rs:786-842`) unchanged: a
  row with `sign_out` runs it (10 s, `connection_env`); a failed sign-out keeps the folder and
  the connection and asks the second question. A row without `sign_out`: after the
  confirmation the folder is removed permanently (no Trash), link-safe through `own_entry`.
- **Form.** The first field "Agent": "Default agent", then each passed, installed row by the
  name the agents list shows. The second field keeps its label "Connection"; for the default
  agent today's kinds; for another agent only "Subscription account", and the kinds drop the
  "(default agent)" suffix once another agent can be chosen. Hint: "Signs in to `<command>` with
  a sign-in of its own in a folder of its own."
- **A6.** `account_sign_in_tab_state` answers `address`: the last printed sign-in address of
  the run, held in memory only (never written or logged), passing `good_address` (https,
  `ADDRESS_MAX`, no format characters) for every agent, cleared when the run ends or the
  connection is deleted; a code part that mounts late shows it.

## Tests

`app/src-tauri/tests/helpers/agent_accounts.rs`: the fake agent is `node` with a script as its
first argument (so it runs on every system). It honours `PEROUN_FAKE_AGENT_HOME`, logs every call
with its full environment to a file, prints `https://sign-in.invalid/fake` on `login`, writes
`creds.json` into the folder on a fake code, answers `status` with "Signed in as fake-user" or
"Not signed in", and `logout` empties the folder. A row with the fake's spec is injected through
`Deps.rows` (`clear_env` = `FAKE_AGENT_TOKEN`, `FAKE_AGENT_BASE_URL`; `fixed_env` =
`FAKE_AGENT_STORE=file`).

`app/src-tauri/tests/account_agents.rs`, each test seeding `FAKE_AGENT_TOKEN=fake-owner-token`
and `FAKE_AGENT_BASE_URL=https://owner.invalid` in the parent environment:

- `a_new_agent_account_folder_is_empty_and_own`; `a_link_in_its_place_is_refused`.
- `every_call_gets_the_connection_env`: status, the sign-in tab's `PtySpec`, a run and sign-out
  each have the variable = the folder, `FAKE_AGENT_STORE=file`, and neither seeded variable.
- `status_by_args` (signed in / not / exit 1 → not).
- `status_by_files` (`creds.json` present; empty; a link to a file outside → not signed in; a
  `../x` path refused at load).
- `an_empty_folder_reads_not_signed_in_without_a_run` (the call log stays empty).
- `sign_in_opens_a_terminal_tab_with_the_arguments`.
- `delete_signs_out_first_in_the_connection_env`: `logout` logged before the folder goes, with
  the connection env.
- `a_failed_sign_out_keeps_the_folder` (the fake's `logout` exits 1: folder and connection
  stay, the second question is asked).
- `a_row_without_sign_out_removes_the_folder_for_good` (not in the Trash).
- `an_unknown_agent_is_refused`; `a_row_not_for_this_system_is_refused`.
- `a_late_state_call_gets_the_address` (after the print: the address; after the end: `None`);
  `a_bad_address_is_not_kept` (`http://`, too long, a format character).

`crates/peroun-agents/tests/account_rows.rs`: every row with `account` has a `home_var` not in
`HOME`, `USERPROFILE` or `XDG_*`, a non-empty `sign_in` and `systems`; each passed row's values
are the probe amendment's table, as literals.

`app/ui/tests/p13-accounts/`: `the_form_asks_the_agent_first` (first field "Agent", "Default
agent" and the mocked installed rows with accounts; a row without one absent);
`another_agent_offers_one_kind` ("Subscription account" only; the hint's command in a `code`
element); `the_default_agent_keeps_its_kinds`; `the_second_field_is_still_connection`;
`a_late_code_part_shows_the_address`.

## Gate

`cargo xtask check --fast`; clippy; `cargo xtask windows-check`; targeted cargo tests; `cd
app/ui && npx vitest run && npx tsc --noEmit`; the hosted run on `ci/p13-c`. Never a real agent
program in a test.
