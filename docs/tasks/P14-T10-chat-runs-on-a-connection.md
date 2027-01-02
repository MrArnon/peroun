---
id: P14-T10
title: "Chat runs on an agent connection and the side-by-side test"
plan: plan-14-release-1-3-1
status: todo
depends_on: [P14-T03]
test_commit: null
feat_commit: null
---

# P14-T10: Chat runs on an agent connection and the side-by-side test

Lane A2, branch `lane/p14-a2` from `lane/p14-int` after lane A's merge (it calls lane A's
`connection_env` and `write_fixed_config`); its blind tests may be written on P14-T02's base.
Spec A7, O6's core layer and the design review's DR4, DR6, DR26, DR27 and DR-F Minor 8 (R6's
acceptance test). Runs on the hosted runners (`ci/p14-a2`) before its merge, Windows among them.

## Files

- Modify: `app/src-tauri/src/agent/connection_start.rs` (the stubs' bodies). `start_request_in`,
  `start_refusal`, `start_agent_in` and every refusal call are P14-T02's frozen hunks.
- Changelog: `changelog.d/agent-connections-runs.added.md`

## Behaviour

- **`launch_env`** (DR4, DR26, DR27), in this order: no profile or "Use my settings" answers
  `Ok(None)`; a row off its spec's `systems` A3's line ("This agent has no account connection on
  this system"; `start_refusal` lets every row with an `account` through, so this is the line
  Windows shows); no store (`profiles` is `None`) or an unknown profile id "This session's
  connection was deleted" (a resume never falls back to "Use my settings"); a kind other than
  `AgentAccount` for another agent "Only the default agent uses connection profiles"; an
  `AgentAccount` whose `agent` is not `req.agent_id` "This connection is for another agent"; else
  `write_fixed_config` (its refusal passed on) and `Some(connection_env(folder, spec,
  owner_env))`.
- **`refuse_on_connection`** (A7): a session whose `session_profile` is an agent connection
  refuses the agent's own protocol and terminal sign-in ("Sign in to this connection in
  Settings, under Connections"); any other session `Ok(())`.
- **Side by side** (O6, R6): sessions of the default agent on a subscription connection,
  `codex-acp` on a folder connection, `copilot` and `gemini` on "Use my settings" start and stay
  live at once; each `session/start` carries only its own connection's environment and, for the
  folder connection, its `connection`.

## Tests

Fake programs only (scripts in a temporary folder); a temporary home and profile store; a
chosen program per row in `AgentsState`; a temporary search path through `start_request_in`;
never `login_path`, `owner()` or a real agent (DR8).

`app/src-tauri/tests/agent_account_runs.rs`: `a_run_on_a_connection_gets_its_env`;
`a_connection_of_another_agent_is_refused`; `use_my_settings_passes_no_env`;
`a_deleted_connection_is_refused_on_resume`; `no_store_is_a_deleted_connection` (`None` with a
real profile id, DR27);
`a_session_on_a_connection_refuses_the_agent_s_own_sign_in` (`agent_authenticate` and
`agent_sign_in_terminal`); `the_default_is_never_the_kind`; `a_bad_fixed_config_refuses_the_run`;
`windows_refuses_the_kind` (`cfg(windows)`, hosted).
`app/src-tauri/tests/agents_side_by_side.rs` (spec O6, core layer): `AgentHost` with a fake
sidecar that records each `session/start`: `four_starts_are_live_together`;
`only_the_folder_connection_carries_env` (`codex-acp`'s `env`, `unset` and `unsetPrefixes: []`
and `connection`; none of the four keys for `copilot` and `gemini`; `configDir` and no `env`
for the default agent); `each_session_keeps_its_own_profile` (`session_profile`);
`two_folder_connections_carry_two_folders`; each resolved program path under the temporary
folder. The folder part is `cfg(not(windows))`; on Windows the folder start asserts A3's line and
the other three still run together.

## Gate

`cargo xtask check --fast`; clippy; `cargo xtask windows-check`; targeted cargo tests; the
hosted run on `ci/p14-a2`.
