---
id: P6-T08
title: "Agents in the host"
plan: plan-6-other-providers
status: done
depends_on: [P6-T07]
test_commit: 5c1ecdf559668f0a473ab2aa13a29a32033de877
feat_commit: 5e959199074fb5a959e5c0964bf4a380bac7989a
---

# P6-T08: Agents in the host

Lane B, after P6-T07. Plan: `docs/plans/plan-6-other-providers.md`; spec Sections 2, 4, 6, 7 and 8.
The core's side of an ACP session: `agent_start` resolves the agent and asks for consent, the host
sends the launch to the sidecar and keeps the agent's processes, and the new session commands
reach the sidecar.

## Files

- Modify: `app/src-tauri/src/agent/{host,commands,acp}.rs`, the `agent_start` function in
  `app/src-tauri/src/ipc.rs`, `crates/peroun-paths/src/shell.rs` (the login environment)
- Tests: new `app/src-tauri/tests/agent_acp_host.rs` with its fake sidecar scripts
  `app/src-tauri/tests/fake-sidecar-acp-*.mjs` (the test author's); new
  `crates/peroun-paths/tests/login_env.rs`
- Changelog: none

## Behaviour

- **Starting.** `agent_start` with `agentId`: `resolve` with the login-shell `PATH` and, on
  Windows, `AGENT_PATHEXT`; `Unknown` answers "Unknown agent"; `NotFound { hint }` answers "The
  agent program was not found" followed by "; install it with <hint>" when there is one;
  `Refused { reason }` answers the reason; `NeedsConsent` runs `ensure_consent` (on a blocking
  thread, as the rewind dialog does) and continues only after "Start"; an `agentId` with a
  `profileId` other than `inherit` is refused with "Only the default agent uses connection
  profiles", and one with a permission mode with "This agent uses its own modes"; then
  the host starts the session with the launch. Without `agentId`, nothing changes.
- **The host's launch.** `AgentHost::start_agent(req, launch)` validates as `start_with` does,
  except that a resume id is checked by `valid_acp_session_id` (the pattern `ACP_SESSION_ID`,
  below) instead of `valid_session_id`, and that a `cwd` failing
  `peroun_index::is_plain_local_folder` (one starting with `\\` or `//`) is refused with "This
  folder is not on this computer" before anything touches it. It records the session with
  `agent_id: Some(launch.agent_id)`, and sends `session/start` with `{ sessionKey, cwd, resumeId?,
  agent: { program, args, name } }`, no `claudePath`, no `settings`, no `env` and no
  `stripAuthEnv`: the sidecar's process environment is already the login shell's (below). The
  16-program line from the sidecar is answered as it comes.
- **The login environment.** `peroun_paths::shell`'s probe (Unix) prints the `PATH` first in its own
  NUL-framed block, then the agent variables, then every variable, NUL-separated, with `env -0`
  between markers (P6-S1's E9: a value holding a newline and a `NAME=…` line stays one value), and
  reads its output up to 3 × `MAX_LOGIN_ENV_BYTES` + 65,536 B, draining the rest so the shell exits
  normally, so a large environment never loses the `PATH` (spec amendment 11); `LoginShell.env`
  keeps them: names matching `[A-Za-z_][A-Za-z0-9_]*`, without `NESTED_SESSION_VARS`, in the shell's
  order, at most `MAX_LOGIN_VARS` and `MAX_LOGIN_ENV_BYTES` in all, counted as P6-T02 defines it
  (the sum of `name.len() + 1 + value.len()` over the variables kept; past either, `env` is empty,
  so nothing half read is used); `agent_vars` and `PATH` are read as before. `sidecar_spec` then
  sets `SidecarSpec.env` to `LoginShell.env` with `PATH` replaced by the merged `PATH` (for a launch
  from a terminal, only the login variables the app's own environment lacks; spec amendment 12);
  with no login shell (Windows, a probe that failed or timed out) it stays the merged `PATH` alone,
  as today.
- **Loader variables.** `spawn_sidecar` builds the sidecar's environment from the app's own
  variables overlaid with `SidecarSpec.env`, passes it through P6-T02's `peroun_paths::sidecar_env`,
  removes every loader variable and every incoming prefixed name from the child, and sets the
  result; so the sidecar's `node` never sees a loader variable and the agents get them back
  (P6-T02's `agentEnv`), on every system.
- **No value in a log.** `SidecarSpec` loses `#[derive(Debug)]` for a hand-written `Debug` that
  prints `node`, `searched`, `script` and the names of `env` only; `LoginShell`'s names-only
  `Debug` (P6-T02) covers its `env`.
- **Time-outs.** The host's request time-out stays 30 s except: `session/start` with an `agent`
  `ACP_START_TIMEOUT` (45 s), `agent/describe` `AGENT_DESCRIBE_TIMEOUT` (45 s) and
  `agent/listSessions` `AGENT_LIST_TIMEOUT` (75 s), each scaled by the host's request time-out
  over 30 s, so `AgentHost::with_request_timeout` shortens them in tests in the same ratio.
  `session/authenticate` answers at once (P6-T05), so it keeps the base time-out.
- **Closed histories.** Closed ACP sessions' histories together keep at most
  `MAX_CLOSED_ACP_HISTORY_BYTES`; the oldest closed are emptied to their last entry, the `closed`
  event (spec amendment 16).
- **History.** An ACP session's kept events are capped at `MAX_ACP_HISTORY_BYTES` of JSON besides
  the count every session has; the oldest go first, as the count cap drops them. The default
  agent's sessions are unchanged.
- **Mode updates.** `drop_disallowed_mode_updates` and the default agent's mode list apply to
  default-agent sessions only; an ACP session's `modeChanged` and `agentModes` pass unchanged.
- **Commands** (`agent/acp.rs`): `agent_set_agent_mode(key, modeId)` sends
  `session/setAgentMode`, `agent_set_config(key, configId, value)` `session/setConfig`, and
  `agent_authenticate(key, methodId)` `session/authenticate`, each only for an ACP session ("This
  session's agent has no such setting" otherwise) with the lengths checked first against
  `MAX_MODE_OR_VALUE_CHARS` (a mode id or a select's value), `MAX_CONFIG_ID_CHARS` and
  `MAX_AUTH_METHOD_ID_CHARS`, the constants of `agent/acp.rs` (N accepted, N + 1 refused with
  "invalid params"). `agents_describe(id)`: resolve, `ensure_consent`, then
  `describe_agent(launch, data folder)`, whose answer is the sidecar's `AgentDescription` JSON
  passed through unchanged; the sidecar is started for it when none runs. `agents_describe` and
  `agent_start` with an `agentId` are `async` and run their body with
  `tauri::async_runtime::spawn_blocking`, as `ipc.rs` does, since a dialog or a 45 s request must
  not block the main thread.
- **Listing for history.** `list_agent_sessions(launch, cwd)` sends `agent/listSessions` with the
  launch and `cwd` the same way and answers the sidecar's `Listing` JSON (P6-T09 calls it with the
  app's data folder after consent).
- **Ending agent processes.** The host's list of `AgentPid`s (P6-T02, from `agent/process`) is
  ended when the host sees the sidecar end for any reason (its reader's end of input, a forced
  kill, a generation change), and in `shutdown` after the sidecar's own close: each entry's tree
  through `end_agent_tree(entry)`, then the list is cleared. `end_agent_tree` never ends a pid of
  1 or less, the app's own pid, or the app's own process group id (Unix); it reads the
  process with that pid: none (on Unix the group can then only be the agent's, since a group id is
  not reused while the group lives) → `killpg(pid, SIGKILL)`; one whose start time, read from the
  system (`proc_pidinfo` on macOS, `/proc/<pid>/stat` with the boot time on Linux,
  `GetProcessTimes` on Windows), is within `PID_START_TOLERANCE` of `start_ms` →
  `guard::kill_tree(pid)`; any other
  → skipped. On Windows a missing root is skipped (its tree cannot be found).
- **Live sessions.** `LiveSession.agent_id` is the session's agent id or `None`; `agent_list`
  answers it.

## Interfaces

```rust
impl AgentHost {
    pub fn start_agent(&self, req: StartRequest, launch: &Launch) -> Result<String, String>;
    pub fn set_agent_mode(&self, key: &str, mode_id: &str) -> Result<(), String>;
    pub fn set_config(&self, key: &str, config_id: &str, value: &Value) -> Result<(), String>;
    pub fn authenticate(&self, key: &str, method_id: &str) -> Result<(), String>;
    pub fn describe_agent(&self, launch: &Launch, cwd: &Path) -> Result<Value, String>; // P6-T02 stub
    pub fn list_agent_sessions(&self, launch: &Launch, cwd: &Path) -> Result<Value, String>; // same
    pub fn agent_pids(&self) -> Vec<AgentPid>;               // from P6-T02
}
// agent/acp.rs
pub const ACP_SESSION_ID: &str = r"^[A-Za-z0-9][A-Za-z0-9._:-]{0,127}$";
pub fn valid_acp_session_id(id: &str) -> bool;
pub const ACP_START_TIMEOUT: Duration = Duration::from_secs(45);
pub const AGENT_DESCRIBE_TIMEOUT: Duration = Duration::from_secs(45);
pub const AGENT_LIST_TIMEOUT: Duration = Duration::from_secs(75);
pub fn end_agent_tree(entry: AgentPid) -> bool;              // true when it sent the end
pub fn may_end(pid: u32, own_pid: u32, own_group: u32) -> bool;   // the pid guard alone
// peroun-paths (shell.rs)
pub fn parse_shell_env(output: &[u8]) -> Vec<(String, String)>;   // LoginShell.env from a probe
// agent/host.rs: SidecarSpec keeps its fields; impl fmt::Debug for SidecarSpec (names only)
```

`agent_start`'s consent step takes `&dyn AgentConsent` through a testable function
`start_request(state, agents, consent, req) -> Result<String, String>` in
`agent/commands.rs`, which the `#[tauri::command]` calls with `NativeConsent`.

## Tests

`app/src-tauri/tests/agent_acp_host.rs`, with fake sidecar scripts that log each request line and
answer as each test needs, and a fake `AgentConsent`:

- `start_with_an_agent_sends_its_launch`: the sidecar's log shows `session/start` with `agent`
  `{ program, args, name }` and none of `claudePath`, `settings`, `env`, `stripAuthEnv`.
- `no_agent_starts_without_consent`: with `NeedsConsent` the fake consent is asked once with the
  command and the program; "Cancel" answers "The agent was not started" and the sidecar's log
  shows no `session/start`; "Start" saves the consent and starts.
- `unknown_missing_or_refused_agents_say_so`: an unknown id, a row not found with its hint, and
  a program path with U+202E (`Refused`).
- `agents_take_no_profile_or_permission_mode`: an `agentId` with a profile, or with a permission
  mode, is refused with its line and nothing reaches the sidecar.
- `live_sessions_carry_their_agent`: `agent_list` answers `agentId` for an ACP session and `null`
  for a default one.
- `acp_resume_ids_use_the_protocol_pattern`: `a.b:c-1` is accepted for an ACP session and refused
  for a default one; `-x` and 129 characters are refused for both.
- `network_folders_are_refused`: `\\host\share`, `\\?\UNC\host\x` and `//host/x` as an ACP
  start's `cwd` are refused and nothing reaches the sidecar.
- `acp_requests_have_their_own_time_outs`: with `with_request_timeout(300 ms)`, a fake sidecar
  that answers `session/start` with an agent after 350 ms, `agent/describe` after 350 ms and
  `agent/listSessions` after 650 ms gets each answer, while `session/setAgentMode` answered after
  350 ms times out.
- `agent_mode_config_and_sign_in_reach_the_sidecar`: the three commands send their methods with
  their params; on a default-agent session each is refused.
- `mode_filter_applies_to_the_default_agent_only`: a default session's disallowed `modeChanged`
  is still dropped; an ACP session's `modeChanged` to the same mode and its `agentModes` pass.
- `acp_history_is_capped_in_bytes`: an ACP session sent 100 events of 1 MiB keeps the newest
  that fit in `MAX_ACP_HISTORY_BYTES`; a default session's history is unchanged.
- `agent_process_notifications_are_kept_not_forwarded`: `agent/process` updates `agent_pids` and
  reaches neither the emitted events nor any history.
- `agent_trees_end_with_the_sidecar` (Unix and the Windows runner): a fake sidecar reports the pid
  and start time of a sleeping process the test started (in its own group on Unix), then exits;
  the process is gone within 2 s.
- `agent_trees_end_at_quit` (Unix and the Windows runner): the same with `shutdown`.
- `pid_guards_hold`: `may_end` refuses 0, 1, the app's pid and its group; `end_agent_tree` skips a
  live process whose start time is 10 s from the recorded one.
- `describe_needs_consent`: `agents_describe` asks consent first, sends `agent/describe` only
  after "Start", and answers the sidecar's JSON unchanged.
- `listing_goes_through_the_host`: `list_agent_sessions(launch, cwd)` sends `agent/listSessions`
  with the launch and `cwd` and answers the sidecar's result.
- `default_agent_start_is_unchanged`: a start without `agentId` sends the same `session/start` as
  before Plan 6 (the existing `agent_host*` tests still pass, and this one compares the params).
- `the_sidecar_gets_no_loader_variables`: with `NODE_OPTIONS=--no-warnings` in the spec's `env`
  and in the test's own environment, a fake sidecar that logs its environment sees no
  `NODE_OPTIONS` and sees `PEROUN_AGENT_ENV_NODE_OPTIONS=--no-warnings`.
- `sidecar_spec_debug_shows_names_only`: `format!("{:?}", spec)` of a spec whose `env` holds
  `ALPHA_TOKEN=secret-token-x` holds `ALPHA_TOKEN` and not `secret-token-x`.
- `setting_lengths_are_checked`: a mode id, a config id and a method id at their constant are
  sent, and one character more is refused and sends nothing.

`crates/peroun-paths/tests/login_env.rs`:

- `login_env_keeps_every_variable_but_peroun_s`: a probe output with three variables, one value
  holding a newline, one nested-session variable and a bad name gives the two good ones in order.
- `login_env_reads_past_the_old_output_limit` (Unix): a fake login shell (a script set as
  `SHELL`) that exports 1,500 variables of 400 B (600,000 B in all) before running the probe gives
  all 1,500 in `env` and its `PATH`.
- `login_env_is_all_or_nothing`: 2,000 variables are kept and 2,001 give an empty `env`;
  variables whose `name.len() + 1 + value.len()` sum to exactly `MAX_LOGIN_ENV_BYTES` are kept,
  and one byte more gives an empty `env`.

## Steps

- [ ] Tests from the test author (blind), red.
- [ ] Implement until green; `cargo xtask check`.
- [ ] Commit `feat(P6-T08): …`; review; set this task `done`.
