---
id: P7-T08
title: "Terminal trees on Windows"
plan: plan-7-packaging-and-release
status: done
depends_on: [P7-T06]
test_commit: 69f9d1743cc8f35019040fa0a985f18d5e63b3b8
feat_commit: 323bc7866bf584203c0b536d1038bfee683222af
---

# P7-T08: Terminal trees on Windows

Lane C, from `main` after lane A (P7-T06) has merged. Plan:
`docs/plans/plan-7-packaging-and-release.md`; spec Section 3 and Decisions 8 and 9. Each terminal
tab's process tree lives in a job on Windows, so closing the tab ends it even when the shell has
already exited.

## Files

- Modify: `crates/peroun-pty/src/lib.rs` (its `use peroun_winproc as _;` line may go once the
  crate is used)
- Tests: new `crates/peroun-pty/tests/windows_tree.rs`
- Changelog: `changelog.d/windows-terminal-trees.fixed.md`: "- On Windows, closing a terminal tab
  ends every program started in it, also those its shell left running after it exited."

## Behaviour

- On Windows, `Pty::spawn`, right after the pseudo console starts the program and its pid is known,
  makes `Job::kill_on_close()` and `assign(pid)`, and keeps the job as a field of the `Pty`.
  Either call failing logs at warning level once for that terminal, "could not hold the
  terminal's processes in a job: <error>", and the `Pty` has no job.
- `kill()` while the process runs: with a job, `terminate()` in place of `taskkill /T`; without
  one, `taskkill /T` as today. The rest of `kill` (the reaper thread, the killer, `normalise`) is
  unchanged. After the process has exited, `kill()` still does nothing.
- Dropping the `Pty` drops the job, which ends whatever is still in it, also when the program has
  exited by itself and `kill()` returned at once.
- Unix is unchanged.

## Interfaces

`peroun_pty::{Pty, PtySpec}` as today: `Pty::spawn(spec, on_output, on_exit) -> io::Result<Pty>`,
`write`, `resize`, `kill`, and `Drop`. `peroun_winproc::{started, Started}` from the spec. The test
author reads `crates/peroun-pty/tests/pty.rs` for how a test answers the pseudo console's cursor
query (`ESC[6n`) and sends a carriage return.

## Tests

`crates/peroun-pty/tests/windows_tree.rs`, `#![cfg(windows)]`. Closing the pseudo console
already ends console programs attached to it (spec Section 3), so the grandchild the red tests
watch is one that is not attached: "the detached grandchild". The test writes two scripts to a
temporary folder: `spawn.js` starts `process.execPath` on `sleeper.js` with the pid file's path
as its argument (`detached: true`, `windowsHide: true`, `stdio: "ignore"`, then `unref()`) and
exits; `sleeper.js` writes its own pid to the file named by its argument and waits 600 s. The
script line `node "<folder>\spawn.js" "<pid file>"` starts it; `detached` gives it no console and
no window, and its parent exits at once, so `taskkill /T` by parent pid cannot reach it. "The
attached grandchild" is `%SystemRoot%\System32\WindowsPowerShell\v1.0\powershell.exe -NoProfile
-NonInteractive -Command "Set-Content -Path '<file>' -Value $PID; Start-Sleep -Seconds 600"`,
which writes its own pid and runs inside the pseudo console. The terminal's program is
`cmd.exe /d /c <script>`, a temporary `.cmd` file holding the lines each test names, so no quoting
nests; `node` is found on `PATH` (the hosted runner has it). "Gone within 30 s" polls `started`
every 100 ms until it answers `Gone` or a different start time; any grandchild still alive at the
end is ended with `taskkill.exe /PID <n> /F`.

- `killing_a_terminal_ends_its_tree`: the lines `PING.EXE -n 3 127.0.0.1 >nul`, the detached
  grandchild's line and `PING.EXE -n 600 127.0.0.1 >nul` (the shell stays running); within 30 s
  the file holds a pid that `started` answers `At(_)` for; `kill()`; the grandchild is gone within
  30 s.
- `a_terminal_that_exits_keeps_its_children_until_dropped`: the lines
  `PING.EXE -n 3 127.0.0.1 >nul`, the detached grandchild's line and `exit 0`; the `on_exit`
  callback runs; once the pid file holds a pid, the grandchild is still `At(_)` 2 s after the
  exit; the `Pty` is kept.
- `a_dropped_terminal_ends_what_its_shell_left`: as the previous test, then the `Pty` is dropped;
  the grandchild is gone within 30 s.
- `an_attached_grandchild_ends_with_the_tab` (green after; it guards what 0.9.0 already did, and if
  it is red before, the orchestrator notes that and goes on): the lines
  `PING.EXE -n 3 127.0.0.1 >nul`, `start "" /b <the attached grandchild>` and `exit 0`; once the
  pid file holds a pid, the `Pty` is dropped; the grandchild is gone within 30 s.

## Steps

- [ ] Test author: the test file in a sparse worktree; `test(P7-T08)`; the orchestrator confirms
  red on `ci/p7-c` (in 0.9.0 the detached grandchild outlives the kill and the drop;
  `an_attached_grandchild_ends_with_the_tab` is expected green; if it is red, that is noted in
  the record and does not hold up the step).
- [ ] Implementer: the job; `cargo xtask check`, `cargo xtask windows-check`, green on `ci/p7-c`
  with the existing `pty.rs` tests; the changelog fragment; `feat(P7-T08)`.
- [ ] Reviewer: Review Focus 4; no window opens in any test.
