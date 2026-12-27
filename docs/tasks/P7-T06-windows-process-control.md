---
id: P7-T06
title: "Windows process control"
plan: plan-7-packaging-and-release
status: todo
depends_on: [P7-T05]
test_commit: null
feat_commit: null
---

# P7-T06: Windows process control

Lane A. Plan: `docs/plans/plan-7-packaging-and-release.md`; spec Section 1 and Decisions 6, 8
and 10. The bodies of `peroun-winproc`: start times by system call and job objects. This is the
workspace's only `unsafe` code; ADR 0017 and the AGENTS.md row (P7-T05) set its rules.

## Files

- Modify: `crates/peroun-winproc/src/{lib,windows}.rs` (bodies only; signatures frozen)
- Tests: new `crates/peroun-winproc/tests/{times,jobs}.rs`
- Changelog: none (lanes B and C carry the user-visible lines)

## Behaviour

- `filetime_to_unix_ms(ticks)`: `None` when `ticks < FILETIME_UNIX_EPOCH`, else
  `Some((ticks - FILETIME_UNIX_EPOCH) / 10_000)`.
- `open_error_means_gone(code)`: `code == ERROR_INVALID_PARAMETER`.
- `started(pid)`: `OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION | SYNCHRONIZE, FALSE, pid)`;
  failing, `Gone` when `open_error_means_gone(GetLastError())`, else `Unknown`; then
  `WaitForSingleObject(h, 0) == WAIT_OBJECT_0` is `Gone`; then `GetProcessTimes` and
  `filetime_to_unix_ms` of the creation time is `At(ms)`, and a failure or `None` is `Unknown`.
  The handle is closed on every path.
- `Job::kill_on_close()`: `CreateJobObjectW(null, null)`, then `SetInformationJobObject` with
  `JobObjectExtendedLimitInformation` whose `LimitFlags` are `JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE |
  JOB_OBJECT_LIMIT_BREAKAWAY_OK`; a failed set closes the new handle and answers the error.
- `assign(pid)`: `OpenProcess(PROCESS_SET_QUOTA | PROCESS_TERMINATE, FALSE, pid)`, then
  `AssignProcessToJobObject`; the process handle is closed either way.
- `terminate()`: `TerminateJobObject(job, 1)`.
- `process_ids()`: `QueryInformationJobObject` with `JobObjectBasicProcessIdList` into a buffer
  sized for 64 ids; while the answer says more processes are in the job than the buffer holds
  (`ERROR_MORE_DATA`, or `NumberOfAssignedProcesses > NumberOfProcessIdsInList`), the buffer
  doubles, up to 65,536 ids; the list read last is answered. The buffer is a `Vec<usize>` sized so
  its bytes cover the structure's header and ids, so its alignment is the structure's.
- `Drop for Job` closes the handle (`CloseHandle`), ignoring its result.
- Errors: `io::Error` from `GetLastError` whose message starts with the failed call's name, for
  example `"OpenProcess: Access is denied. (os error 5)"`.
- Every `unsafe` block holds exactly one system call and a `// SAFETY:` comment that says why each
  pointer and handle argument is valid; handles live in the private owned type from P7-T05.

## Interfaces

The spec's [Interfaces](../specs/2026-12-29-packaging.md#interfaces) for `peroun-winproc`.
Test helpers: start children with `std::os::windows::process::CommandExt::creation_flags` and
`CREATE_NO_WINDOW` (`0x0800_0000`); `CREATE_BREAKAWAY_FROM_JOB` is `0x0100_0000`; programs by
full path under `%SystemRoot%\System32` (`cmd.exe`, `PING.EXE`, `taskkill.exe`).

## Tests

`tests/times.rs` (the first three on every system, the rest `#[cfg(windows)]`):

- `filetime_converts_at_and_after_the_epoch`: `FILETIME_UNIX_EPOCH` is `Some(0)`, plus 9,999 is
  `Some(0)`, plus 10,000 is `Some(1)`; `134_429_760_000_000_000` is `Some(1_798_502_400_000)`
  (2026-12-29T00:00:00Z); `u64::MAX` is `Some((u64::MAX - FILETIME_UNIX_EPOCH) / 10_000)`.
- `filetime_before_1970_is_none`: `0` and `FILETIME_UNIX_EPOCH - 1` are `None`.
- `open_errors_classify`: 87 is gone; 0, 5 and 6 are not.
- `a_live_child_has_its_start_time`: the wall clock in milliseconds before and after spawning
  `PING.EXE -n 30 127.0.0.1`; `started(pid)` is `At(ms)` with `before - 1_000 <= ms <= after +
  1_000`; the child is killed and waited for.
- `an_exited_child_is_gone`: `cmd.exe /d /c exit 0`, waited for while the test still holds its
  `Child`: `Gone`; and `Gone` after the `Child` is dropped.
- `a_pid_that_never_existed_is_gone`: `started(0xFFFF_FFFC)` is `Gone`.
- `start_times_are_quick`: 200 calls of `started(std::process::id())` each answer `At(_)`, in
  under 2 s in all.

`tests/jobs.rs` (all `#[cfg(windows)]`). "Gone within 30 s" polls `started` every 100 ms. A
child that must be in the job before it starts its own child first waits about 2 s
(`PING.EXE -n 3 127.0.0.1 >nul`), so the test's `assign` comes first:

- `children_join_the_job`: a job; `cmd.exe /d /c "PING.EXE -n 3 127.0.0.1 >nul & PING.EXE -n 600
  127.0.0.1 >nul"` assigned; within 30 s `process_ids()` holds the child's pid and one other pid,
  the same other pid on two polls 1 s apart. The job is terminated at the end.
- `terminating_a_job_ends_child_and_grandchild`: as above until the grandchild's pid is known;
  `terminate()`; the child and the grandchild are gone within 30 s, and the child's exit code is
  1.
- `dropping_a_job_ends_what_is_left`: `cmd.exe /d /c "PING.EXE -n 3 127.0.0.1 >nul & start /b
  PING.EXE -n 600 127.0.0.1 >nul & exit 0"` assigned; the child exits with 0; then
  `process_ids()` holds exactly one pid, which `started` answers `At(_)` for, again 1 s later;
  the job is dropped; that pid is gone within 30 s.
- `breaking_away_on_request_leaves_the_job`: the test binary runs itself
  (`std::env::current_exe()`, arguments `--exact breakaway_helper --nocapture`, environment
  `PEROUN_WINPROC_HELPER=breakaway`) as the child and assigns it; the helper, a `#[test]` that
  returns at once unless that variable is set, waits 2 s, starts `PING.EXE -n 600 127.0.0.1` with
  `CREATE_BREAKAWAY_FROM_JOB | CREATE_NO_WINDOW`, prints `pid=<n>` and exits. The start succeeds
  (it would fail without `BREAKAWAY_OK`); after the job is dropped the ping is still `At(_)` 3 s
  later; the test then ends it with `taskkill.exe /PID <n> /F`.
- `assigning_a_gone_pid_fails`: `assign(0xFFFF_FFFC)` is an error whose message starts with
  `OpenProcess`.
- `a_process_in_another_job_can_join`: `PING.EXE -n 600 127.0.0.1` assigned to one job, then to a
  second; both succeed; terminating the second ends it within 30 s.
- `a_long_process_list_is_read`: 70 `PING.EXE -n 600 127.0.0.1` children, each assigned;
  `process_ids()` holds all 70 pids (the buffer grew past 64); the job is terminated and every
  child is gone within 30 s.

## Steps

- [ ] Test author: both files in a sparse worktree; `test(P7-T06)`; the orchestrator confirms red
  on the hosted Windows runner (`ci/p7-a`) and on macOS for the three arithmetic tests.
- [ ] Implementer: the bodies; `cargo xtask check`, `cargo xtask windows-check`, and green on
  `ci/p7-a`, including the coverage floor for the crate on Windows; `feat(P7-T06)`.
- [ ] Reviewer: Review Focus 1 and 2 of the plan; every `unsafe` block read line by line against
  the function's documented contract.
