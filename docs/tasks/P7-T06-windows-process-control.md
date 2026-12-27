---
id: P7-T06
title: "Windows process control"
plan: plan-7-packaging-and-release
status: done
depends_on: [P7-T05]
test_commit: a27df88517ac00c09a98fe8c966d6d7a39991354
feat_commit: 934d156ad5e31eb394a804cc844a834aa25509d1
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
  `WaitForSingleObject(h, 0)` answering `WAIT_OBJECT_0` is `Gone` and `WAIT_FAILED` is `Unknown`;
  then `GetProcessTimes` and
  `filetime_to_unix_ms` of the creation time is `At(ms)`, and a failure or `None` is `Unknown`.
  The handle is closed on every path.
- `Job::kill_on_close()`: `CreateJobObjectW(null, null)` (a null security-attributes pointer,
  so the handle is not inherited), then `SetInformationJobObject` with
  `JobObjectExtendedLimitInformation`: a `JOBOBJECT_EXTENDED_LIMIT_INFORMATION` built with
  `Default::default()` (never `mem::zeroed`) whose `BasicLimitInformation.LimitFlags` is
  `JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE` alone, with no breakaway flag (spec Section 1, "The
  runtime's own job"); a failed set closes the new handle and answers the error.
- `assign(pid)`: `OpenProcess(PROCESS_SET_QUOTA | PROCESS_TERMINATE, FALSE, pid)`, then
  `AssignProcessToJobObject`; the process handle is closed either way.
- `terminate()`: `TerminateJobObject(job, 1)`.
- `process_ids()`: `QueryInformationJobObject` with `JobObjectBasicProcessIdList` into a buffer
  sized for 64 ids; while the answer says more processes are in the job than the buffer holds
  (`ERROR_MORE_DATA`, or `NumberOfAssignedProcesses > NumberOfProcessIdsInList`), the buffer
  doubles, up to 65,536 ids; the list read last is answered. The buffer is a `Vec<usize>` sized so
  its bytes cover the structure's header and ids, so its alignment is the structure's. The answer
  is decoded in safe code (64-bit targets only): word 0's low 32 bits are
  `NumberOfAssignedProcesses`, its high 32 bits `NumberOfProcessIdsInList`, and the ids are words
  1 onwards, each cast to `u32`.
- `Drop for Job` closes the handle (`CloseHandle`), ignoring its result.
- Errors: `io::Error` from `GetLastError` whose message starts with the failed call's name, for
  example `"OpenProcess: Access is denied. (os error 5)"`.
- Every `unsafe` block holds exactly one system call and a `// SAFETY:` comment that says why each
  pointer and handle argument is valid; handles live in the private owned type from P7-T05,
  which is neither `Clone` nor `Copy`.

## Interfaces

The spec's [Interfaces](../specs/2026-12-29-packaging.md#interfaces) for `peroun-winproc`.
Test helpers: start children with `std::os::windows::process::CommandExt::creation_flags` and
`CREATE_NO_WINDOW` (`0x0800_0000`); `CREATE_BREAKAWAY_FROM_JOB` is `0x0100_0000`; programs by
full path under `%SystemRoot%\System32` (`cmd.exe`, `PING.EXE`, `taskkill.exe`,
`WindowsPowerShell\v1.0\powershell.exe`); `node` from `PATH` (the hosted runner has it). A
console child started without a window gets a console host of its own, which usually joins the
job too, so tests never count a job's processes: they find the processes they watch by pid files
and assert that sets hold them. "The `powershell.exe` grandchild" is the script line
`"%SystemRoot%\System32\WindowsPowerShell\v1.0\powershell.exe" -NoProfile -NonInteractive
-Command "Set-Content -Path '<file>' -Value $PID; Start-Sleep -Seconds 600"` (one line), which
writes its own pid to `<file>` (a temporary path). A test that names script lines writes them,
CRLF-separated, to a temporary `.cmd` file and runs `cmd.exe /d /c <that file>` (one argument), so
no quotes are nested through `Command::args`. A pid file is read once its text, trimmed of CR, LF
and spaces, parses as a `u32`, polled every 100 ms for up to 30 s. "Gone within 30 s" polls
`started` every 100 ms until it answers `Gone`, or `At` a start time other than the one read
before (the pid was reused). The files under `tests/` hold no `unsafe` keyword and no
`unsafe_code` token, not even in a comment or a string: P7-T09's `unsafe code` step reads them
and allows `unsafe` only in `src/windows.rs`.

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

`tests/jobs.rs` (all `#[cfg(windows)]`). A child that must be in the job before it starts its
own child first waits about 2 s (`PING.EXE -n 3 127.0.0.1 >nul`, or `setTimeout` in `node`), so
the test's `assign` comes first. "The grandchild's pid" is the one its pid file holds, read as
Interfaces says.

- `children_join_the_job`: a job; the script lines `@PING.EXE -n 3 127.0.0.1 >nul` and the
  `powershell.exe` grandchild, run as Interfaces says and assigned; once the grandchild's pid is
  known, `process_ids()` holds the child's pid and the grandchild's. The job is terminated at the end.
- `terminating_a_job_ends_child_and_grandchild`: as above; `process_ids()` is read and kept;
  `terminate()`; the child and the grandchild are gone within 30 s, the child's exit code is 1,
  and every pid of the kept list is gone within 30 s.
- `dropping_a_job_ends_what_is_left`: the script lines `@PING.EXE -n 3 127.0.0.1 >nul`, a line of
  `start "" /b`, a space and the `powershell.exe` grandchild's line, and `exit 0`, assigned (`start
  ""` gives the empty window title, so the quoted program path is the program); the child exits with
  0; the grandchild's pid is in `process_ids()` and `started` answers `At(_)` for it, again 1 s
  later; `process_ids()` is read and kept; the job is dropped; the grandchild and every pid of the
  kept list are gone within 30 s.
- `breaking_away_is_refused`: the test binary runs itself (`std::env::current_exe()`, arguments
  `--exact breakaway_helper --nocapture`, environment `PEROUN_WINPROC_HELPER=breakaway`) as the
  child and assigns it. `breakaway_helper` is a `#[test]` that returns at once unless that
  variable is set; then it waits 2 s, tries to start `PING.EXE -n 600 127.0.0.1` with
  `CREATE_BREAKAWAY_FROM_JOB | CREATE_NO_WINDOW` and null stdin, stdout and stderr, prints
  `refused=<raw os error>` when the start fails or `pid=<n>` when it starts, and exits 0. After
  `pid=<n>` it ends that ping with `taskkill.exe /PID <n> /F`, unless `PEROUN_WINPROC_KEEP` is
  set, which keeps it running. The test reads the child's output: a line `refused=5` (access
  denied: the helper is directly in the job, which permits no breakaway).
- `breaking_away_under_node_stays_in_the_job`: the test writes `parent.js`, which waits 2 s, then
  runs `process.argv[2]` with the arguments `--exact breakaway_helper --nocapture` through
  `child_process.spawnSync` (not detached, `windowsHide: true`, `stdio: "inherit"`) and exits with
  its status. `node parent.js <current_exe>` (with `CREATE_NO_WINDOW`, environment
  `PEROUN_WINPROC_HELPER=breakaway` and `PEROUN_WINPROC_KEEP=1`, stdout piped) is assigned. Its
  output holds a line `pid=<n>` (the helper sat in `libuv`'s job, which allows breakaway, so the
  ping climbed to the test's job and started); `process_ids()` holds `n`; `terminate()`; the ping
  is gone within 30 s.
- `assigning_a_gone_pid_fails`: `assign(0xFFFF_FFFC)` is an error whose message starts with
  `OpenProcess`.
- `a_process_in_another_job_can_join`: `PING.EXE -n 600 127.0.0.1` assigned to one job, then to a
  second; both succeed; terminating the second ends it within 30 s.
- `a_long_process_list_is_read`: 70 `PING.EXE -n 600 127.0.0.1` children, each assigned;
  `process_ids()` holds all 70 pids (the buffer grew past 64; console hosts may be listed too);
  the job is terminated and every child is gone within 30 s.
- `a_node_grandchild_stays_in_the_job` (spec Section 1, "The runtime's own job"): the test writes
  two scripts to a temporary folder. `outer.js` waits 2 s, then starts `process.execPath` on
  `inner.js` with the pid file's path as its argument, not detached (`windowsHide: true`,
  `stdio: "ignore"`), and waits for it to exit. `inner.js` starts `PING.EXE -n 600 127.0.0.1`
  detached (`detached: true`, `windowsHide: true`, `stdio: "ignore"`, then `unref()`), writes the
  ping's pid to the file and exits. `node outer.js` (with `CREATE_NO_WINDOW`) is assigned; once
  the ping's pid is known, `process_ids()` holds it; `terminate()`; the ping is gone within 30 s.
  This is the path the default agent's tools take: `inner.js` sits in `libuv`'s nested job, which
  allows silent breakaway.
- `git_bash_starts_programs_in_the_job`: if `C:\Program Files\Git\bin\bash.exe` is missing, the
  test prints `no Git Bash; skipped` and returns (the hosted runner has it). `<node>` is the
  `node.exe` found on `PATH`; it and each output file are written with `/` separators. The bash
  command is `git --version > '<file>'; '<node>' -v >> '<file>'`. It runs twice, each time with
  its own job and file:
  - the script lines `@PING.EXE -n 3 127.0.0.1 >nul` and `"C:\Program Files\Git\bin\bash.exe" -c
    "<the bash command>"`, run as Interfaces says and assigned (a shell directly in the job, as a
    tab's is);
  - `parent.js`, which waits 2 s, then runs `process.argv[2]` with the arguments `-c` and
    `process.argv[3]` through `child_process.spawnSync` (not detached, `windowsHide: true`,
    `stdio: "ignore"`): `node parent.js <bash path> "<the bash command>"` (with
    `CREATE_NO_WINDOW`) assigned (bash under `node`'s own job, as an agent's shell tool is).

  Each time, within 60 s, the file holds a line starting `git version` and a line starting `v`;
  the job is terminated at the end. A breakaway request by the shell's runtime would make these
  starts fail with access denied, so this holds the shell the default agent uses on Windows.

## Steps

- [ ] Test author: both files in a sparse worktree; `test(P7-T06)`; the orchestrator confirms red
  on the hosted Windows runner (`ci/p7-a`) and on macOS for the three arithmetic tests. If
  `a_node_grandchild_stays_in_the_job` or `breaking_away_under_node_stays_in_the_job` stays red
  once the bodies are in, the climb rule is not as the spec reads it; if
  `git_bash_starts_programs_in_the_job` does, Git Bash asks to break away. Either way: stop and
  report, never loosen the test.
- [ ] Implementer: the bodies; `cargo xtask check`, `cargo xtask windows-check`, and green on
  `ci/p7-a`, including the coverage floor for the crate on Windows; `feat(P7-T06)`.
- [ ] Reviewer: Review Focus 1 and 2 of the plan; every `unsafe` block read line by line against
  the function's documented contract.
