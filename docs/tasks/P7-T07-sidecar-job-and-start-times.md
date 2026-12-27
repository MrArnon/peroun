---
id: P7-T07
title: "The sidecar's job and start times"
plan: plan-7-packaging-and-release
status: done
depends_on: [P7-T06]
test_commit: 52471e8b21ae9dac11012e26169ceb3416c70257
feat_commit: dce3f8e40ca70a6c4b19445a1ab223d59126bee7
---

# P7-T07: The sidecar's job and start times

Lane B, from `main` after lane A (P7-T06) has merged. Plan:
`docs/plans/plan-7-packaging-and-release.md`; spec Section 2 and Decisions 7, 9, 10 and 12. On
Windows each sidecar process and everything it starts live in a job the host holds, and start
times come from `peroun_winproc::started`.

## Files

- Modify: `app/src-tauri/src/agent/{host,acp}.rs` (not `SIDECAR_STOP_GRACE` or `KILL_GRACE`),
  `app/src-tauri/src/guard.rs` if the tree kill needs it; `app/src-tauri/src/lib.rs`'s
  `use peroun_winproc as _;` line may be removed once the crate is used
- Tests: new `app/src-tauri/tests/agent_windows_trees.rs`, new
  `app/src-tauri/tests/fake-sidecar-tree.mjs`, new `app/src-tauri/tests/windows_sources.rs`
- Changelog: `changelog.d/windows-agent-trees.fixed.md`: "- On Windows, quitting Peroun, or the
  agent sidecar ending, now ends every program the agents started, also those an agent left
  behind when it exited on its own; ending agents at quit no longer waits for a slow lookup."

## Behaviour

- **The job.** On Windows, `spawn_sidecar`, after the child starts and before the host writes its
  first request, makes `Job::kill_on_close()` and `assign(child.id())`, and keeps the job with
  that sidecar's record. Either call failing logs at warning level, once for that sidecar, "could
  not hold the sidecar's processes in a job: <error>", and the sidecar runs without a job.
- **Ending.** Whenever a sidecar's record ends (after `shutdown`'s steps and `end_all_agents`, or
  after the reader sees the sidecar's output end and the host has run what it runs today for a
  sidecar that exited), the host calls `terminate()` on its job, ignoring the result, and drops
  it. A sidecar started after that has a new job.
- **Start times.** On Windows, `started(pid)` in `agent/acp.rs` maps `peroun_winproc::started`
  (`Gone`, `At(ms)`, `Unknown`) onto its own `Started`; `end_agent_trees` reads each pid in turn.
  The `powershell.exe` script, `started_all`, `started_chunk` and `start_times` (with its tests)
  are removed; `may_end`, `PID_START_TOLERANCE` and `end_if_same` are unchanged. No code path
  starts `powershell.exe` any more, except `notify.rs`'s, which this task does not touch.
- Unix is unchanged.

## Interfaces

`peroun_winproc::{Job, Started, started}` as in the spec; `peroun_lib::{AgentHost, SidecarSpec,
StartRequest}` and `peroun_lib::agent::host::{SIDECAR_STOP_GRACE, KILL_GRACE}` as today. The
fake sidecar protocol is the one `app/src-tauri/tests/fake-sidecar.mjs` answers; the test author
reads the existing fakes and tests under `app/src-tauri/tests/`.

## Tests

`app/src-tauri/tests/agent_windows_trees.rs`, `#![cfg(windows)]`, with
`fake-sidecar-tree.mjs`. The fake answers as `fake-sidecar.mjs` does; on its first request it
starts an intermediate `node` (`windowsHide: true`, `stdio: "ignore"`) that starts a sleeper
`node` (`detached: true`, `windowsHide: true`, `stdio: "ignore"`, unreferenced) and exits at once;
the sleeper writes its own pid to the file named by `FAKE_PID_FILE` and waits 600 s. The sleeper's
parent is then gone, so no tree kill by parent can reach it. With `FAKE_EXIT_AFTER_SPAWN=1` the
fake sidecar exits with 0 once the pid file exists. "Gone within 30 s" polls
`peroun_winproc::started` every 100 ms; the test ends any sleeper still alive with
`taskkill.exe /PID <n> /F`. The intermediate `node` sits in `libuv`'s nested job, which allows
silent breakaway, so these tests also hold spec Section 1's climb rule for the sidecar's tree.

- `quit_ends_what_the_sidecar_started`: an `AgentHost` on the fake starts a default-agent session;
  within 30 s the pid file holds a pid that `started` answers `At(_)` for; `shutdown()`; the
  sleeper is gone within 30 s.
- `a_sidecar_that_exits_takes_its_children`: the same with `FAKE_EXIT_AFTER_SPAWN=1`; once the pid
  file exists, the host is left running; the sleeper is gone within 30 s; then `shutdown()`.

`app/src-tauri/tests/windows_sources.rs` (every system) reads source files under
`CARGO_MANIFEST_DIR` as text:

- `start_times_start_no_powershell`: `src/agent/acp.rs` and `src/guard.rs` hold no
  `powershell`, in any case.
- `the_sidecar_starts_without_a_window`: `src/agent/host.rs` holds `0x0800_0000` or
  `CREATE_NO_WINDOW`.

The fallback when a job cannot be made or joined (one warning, then 0.9.0's behaviour) and the
job's creation before the first request are review only: no test can make the system refuse a
job, and the tests see only that the sidecar's grandchildren end.

## Steps

- [ ] Test author: the tests and the fake in a sparse worktree; `test(P7-T07)`; the orchestrator
  confirms red on `ci/p7-b` (the sleeper outlives both; `start_times_start_no_powershell` is red
  on every system).
- [ ] Implementer: the job, the ending, the start times; `cargo xtask check`,
  `cargo xtask windows-check`, green on `ci/p7-b` with the existing `agent_acp_host.rs` tests of
  `end_agent_tree`; the changelog fragment; `feat(P7-T07)`.
- [ ] Reviewer: Review Focus 3; the job is made before the first request on every spawn path;
  a failed job logs one warning and the sidecar runs as in 0.9.0; `CREATE_NO_WINDOW` kept on the
  sidecar's start.
