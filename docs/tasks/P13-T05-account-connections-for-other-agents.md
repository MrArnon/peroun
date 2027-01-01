---
id: P13-T05
title: "Account connections for other agents"
plan: plan-13-release-1-3-0
status: planned
depends_on: [P13-S1, P13-T02]
test_commit: null
feat_commit: null
---

# P13-T05: Account connections for other agents

Lane C, branch `lane/p13-c` from `lane/p13-int` after P13-T02's merge and the spec's "From the
probe" amendments. Spec A1–A6; Decision 9. Supersedes P11-T10. Runs on the hosted runners
(`ci/p13-c`) before its merge. The agents are those the probe passed; every other row keeps no
account kind. If the probe passed none, this task does A6 only and the form is unchanged.

## Files

- Modify: `app/src-tauri/src/profiles.rs` (`ProfileKind::AgentAccount { agent }`, its folder,
  its isolation, delete), `app/src-tauri/src/agents/account.rs` (status by `AccountSpec`, the
  terminal sign-in for another agent, A6's kept address), `app/src-tauri/src/agents/signin.rs`
  (if the ACP `authenticate` path is used), `crates/peroun-agents/src/rows.rs`
  (`account: Some(..)` for each passed row), `crates/peroun-agents/src/table.rs`
  (`AccountSpec`, `StatusProbe`), `crates/peroun-agents/src/resolve.rs` (the variable on a
  run under the connection), `app/ui/src/profiles/**` except `SignInGuide.tsx`
- Changelog: `changelog.d/agent-accounts.added.md`, `changelog.d/sign-in-address-late.fixed.md`

## Behaviour

- **Kind.** `AgentAccount { agent }` serialises as `{"type":"agentAccount","agent":"<row id>"}`;
  an unknown row id or a row without an account spec is refused on save ("This agent has no
  sign-in Peroun can keep apart"). Its folder is `accounts/<profile id>`, made empty with the
  same link and ownership checks as the default agent's (`TEXT_FOLDER_REFUSED`).
- **Runs.** A run of that agent under the connection gets `home_var` = the folder and the
  parent environment with every variable the row's spec names as the agent's removed; nothing
  of the owner's configuration is copied or read.
- **Status.** `StatusProbe::Args(args, marker)`: the program run with `home_var` set, signed in
  when its output holds `marker` and it exits 0; `StatusProbe::Files(paths)`: signed in when
  every path exists under the folder and is not empty. "Not signed in" with no program run while
  the folder is empty, as the default agent's (Plan 11 §4).
- **Sign-in.** "Sign in…" opens the agent's `sign_in` arguments in a terminal tab under the
  folder, with Plan 11's guide; the browser request goes through the system opener as today.
- **Delete.** `sign_out` run first (10 s time-out) if the row has one; then the folder removed.
- **Form.** The first field "Agent": "Default agent" then each passed, installed row by its
  display name; "Kind" follows (spec A4). The hint names the command in a code span.
- **A6.** `account_sign_in_state` answers `address: Option<String>` (the last printed sign-in
  address of the run, cleared at its end); the code part shows it when it mounts late.

## Tests

`app/src-tauri/tests/helpers/agent_accounts.rs`: a fake agent program (a Node script under a
temporary folder) that honours a fake variable `PEROUN_FAKE_AGENT_HOME`, prints a fake address
`https://sign-in.invalid/fake` on `login`, writes `creds.json` into the folder on a fake code, and
answers `status` with "Signed in as fake-user" or "Not signed in".

`app/src-tauri/tests/account_agents.rs` (a test-only row with the fake's spec):

- `a_new_agent_account_folder_is_empty_and_own`: created empty; a link in its place refused.
- `a_run_gets_only_its_folder`: the run's environment has the fake variable set to the folder and
  none of the owner-side variables the test seeds.
- `status_by_args`: fake answers signed in → signed in; not → not; exit 1 → not.
- `status_by_files`: a `Files(["creds.json"])` spec reads the folder; an empty file reads not.
- `an_empty_folder_reads_not_signed_in_without_a_run`: the fake's call log stays empty.
- `sign_in_opens_a_terminal_tab_with_the_arguments`: the recorded `PtySpec` has the row's
  arguments and the variable.
- `delete_signs_out_first`: the fake's log has `logout` before the folder goes.
- `an_unknown_agent_is_refused`.
- `a_late_state_call_gets_the_address`: after the fake printed its address, a new
  `account_sign_in_state` answers it; after the run ends, `None`.

`crates/peroun-agents/tests/account_rows.rs`: every row with `account` has a non-empty
`home_var` and `sign_in`; each passed row's values are the probe's (the amendment's table, as
literals).
`app/ui/tests/p13-accounts/`:

- `the_form_asks_the_agent_first`: the first field is "Agent" with "Default agent" and the
  mocked installed rows that have accounts; a row without one is not listed.
- `another_agent_offers_one_kind`: choosing a row leaves "Subscription account" only; the hint
  shows the command in a `code` element.
- `the_default_agent_keeps_its_kinds`: all of today's kinds.
- `a_late_code_part_shows_the_address`: a mocked state with `address` shows it on mount.

## Gate

`cargo xtask check --fast`; clippy; `cargo xtask windows-check`; targeted cargo tests; `cd
app/ui && npx vitest run && npx tsc --noEmit`; the hosted run on `ci/p13-c`. Never a real
agent program in a test.
