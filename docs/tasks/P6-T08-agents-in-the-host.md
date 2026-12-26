---
id: P6-T08
title: "Agents in the host"
plan: plan-6-other-providers
status: todo
depends_on: [P6-T07]
test_commit: null
feat_commit: null
---

# P6-T08: Agents in the host

Lane B, after P6-T07. Plan: `docs/plans/plan-6-other-providers.md`; spec Sections 2, 4, 6, 7 and 8.
The core's side of an ACP session: `agent_start` resolves the agent and asks for consent, the host
sends the launch to the sidecar and keeps the agent's processes, and the new session commands
reach the sidecar.

## Files

- Modify: `app/src-tauri/src/agent/{host,commands,acp}.rs`, the `agent_start` function in
  `app/src-tauri/src/ipc.rs`
- Tests: new `app/src-tauri/tests/agent_acp_host.rs` with its fake sidecar scripts
  `app/src-tauri/tests/fake-sidecar-acp-*.mjs` (the test author's)
- Changelog: none

## Behaviour

- **Starting.** `agent_start` with `agentId`: `resolve` with the login-shell `PATH` and
  `PATHEXT`; `Unknown` answers "Unknown agent"; `NotFound { hint }` answers "The agent program was
  not found" followed by "Install it with: <hint>" when there is one; `NeedsConsent` runs
  `ensure_consent` (on a blocking thread, as the rewind dialog does) and continues only after
  "Start"; then the profile is ignored (an `agentId` with a `profileId` other than `inherit` is
  refused with "Only the default agent uses connection profiles") and the host starts the session
  with the launch. Without `agentId`, nothing changes.
- **The host's launch.** `AgentHost::start_agent(req, launch)` validates as `start_with` does,
  except that a resume id is checked by `valid_acp_session_id` (the pattern `ACP_SESSION_ID`,
  below) instead of `valid_session_id`, and a permission mode is refused ("This agent uses its own
  modes"); it records the session with `agent_id: Some(launch.agent_id)`, and sends
  `session/start` with `{ sessionKey, cwd, resumeId?, agent: { program, args, name } }`, no
  `claudePath`, no `settings`, no `env` and no `stripAuthEnv`: the sidecar's environment is
  already the login shell's without Peroun's session variables. The 16-session line from the
  sidecar is answered as it comes.
- **Mode updates.** `drop_disallowed_mode_updates` and the default agent's mode list apply to
  default-agent sessions only; an ACP session's `modeChanged` and `agentModes` pass unchanged.
- **Commands** (`agent/acp.rs`): `agent_set_agent_mode(key, modeId)` sends
  `session/setAgentMode`, `agent_set_config(key, configId, value)` `session/setConfig`, and
  `agent_authenticate(key, methodId)` `session/authenticate`, each only for an ACP session ("This
  session's agent has no such setting" otherwise) with the sidecar's limits checked first (the
  same lengths as P6-T02's routes). `agents_describe(id)`: resolve, `ensure_consent`, then the
  sidecar's `agent/describe` with the launch and the app's data folder as `cwd`; the sidecar is
  started for it when none runs.
- **Listing for history.** `AgentHost::list_agent_sessions(launch) -> Result<Listing, String>`
  sends `agent/listSessions` the same way (P6-T09 calls it after consent); the sidecar's own time
  limit decides, and the host's request time-out is at least 40 s for these two methods.
- **Ending agent processes.** The pid list of P6-T02 is ended with the processes it names: when
  the host sees the sidecar end for any reason (its reader's end of input, a forced kill, a
  generation change), and in `shutdown` after the sidecar's own close, each recorded pid's tree
  is ended (`killpg(pid, SIGKILL)` on Unix, `taskkill /PID <pid> /T /F` on Windows, through
  `guard::kill_tree`), and the list is cleared; a session's `closed` event removes its pid from
  the list.
- **Live sessions.** `LiveSession.agent_id` is the session's agent id or `None`; `agent_list`
  answers it.

## Interfaces

```rust
impl AgentHost {
    pub fn start_agent(&self, req: StartRequest, launch: &Launch) -> Result<String, String>;
    pub fn set_agent_mode(&self, key: &str, mode_id: &str) -> Result<(), String>;
    pub fn set_config(&self, key: &str, config_id: &str, value: &Value) -> Result<(), String>;
    pub fn authenticate(&self, key: &str, method_id: &str) -> Result<(), String>;
    pub fn describe_agent(&self, launch: &Launch, cwd: &Path) -> Result<Value, String>;
    pub fn list_agent_sessions(&self, launch: &Launch, cwd: &Path) -> Result<Value, String>;
    pub fn agent_pids(&self) -> Vec<u32>;                    // from P6-T02
}
pub const ACP_SESSION_ID: &str = r"^[A-Za-z0-9][A-Za-z0-9._:-]{0,127}$";
pub fn valid_acp_session_id(id: &str) -> bool;
```

`agent_start`'s consent step takes `&dyn AgentConsent` through a testable function
`start_request(state, agents, consent, req) -> Result<String, String>` in
`agent/commands.rs`, which the `#[tauri::command]` calls with the native consent.

## Tests

`app/src-tauri/tests/agent_acp_host.rs`, with fake sidecar scripts that log each request line and
answer as each test needs, and a fake `AgentConsent`:

- `start_with_an_agent_sends_its_launch`: the sidecar's log shows `session/start` with `agent`
  `{ program, args, name }` and none of `claudePath`, `settings`, `env`, `stripAuthEnv`.
- `no_agent_starts_without_consent`: with `NeedsConsent` the fake consent is asked once with the
  command and the program; "Cancel" answers "The agent was not started" and the sidecar's log
  shows no `session/start`; "Start" saves the consent and starts.
- `unknown_or_missing_agents_say_so`: an unknown id, and a row not found with its hint.
- `live_sessions_carry_their_agent`: `agent_list` answers `agentId` for an ACP session and `null`
  for a default one.
- `acp_resume_ids_use_the_protocol_pattern`: `a.b:c-1` is accepted for an ACP session and refused
  for a default one; `-x` and 129 characters are refused for both.
- `agent_mode_config_and_sign_in_reach_the_sidecar`: the three commands send their methods with
  their params; on a default-agent session each is refused.
- `agent_process_events_are_kept_not_forwarded`: an `agentProcess` event updates `agent_pids` and
  reaches neither the emitted events nor the history.
- `agent_trees_end_with_the_sidecar` (Unix): a fake sidecar reports the pid of a sleeping process
  the test started in its own group, then exits; the process is gone within 2 s.
- `agent_trees_end_at_quit` (Unix): the same with `shutdown`.
- `describe_needs_consent`: `agents_describe` asks consent first and sends `agent/describe` only
  after "Start".
- `listing_goes_through_the_host`: `list_agent_sessions` sends `agent/listSessions` with the
  launch and answers the sidecar's result.
- `default_agent_start_is_unchanged`: a start without `agentId` sends the same `session/start` as
  before Plan 6 (the existing `agent_host*` tests still pass, and this one compares the params).

## Steps

- [ ] Tests from the test author (blind), red.
- [ ] Implement until green; `cargo xtask check`.
- [ ] Commit `feat(P6-T08): …`; review; set this task `done`.
