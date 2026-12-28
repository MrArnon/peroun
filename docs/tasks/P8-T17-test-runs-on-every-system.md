---
id: P8-T17
title: "Test-runs on every system"
plan: plan-8b-agent-configuration-follow-up
status: done
depends_on: [P8-T15]
test_commit: 8d7e4710448cf0f9d8574f74469e2d92c3465b8b
feat_commit: 940d951f6f32e75d476f870f7dcc3d86fa20cbc6
---

# P8-T17: Test-runs on every system

Lane B, branched from lane A's reviewed P8-T15 commit. Plan:
`docs/plans/plan-8b-agent-configuration-follow-up.md`; spec Section 5 and the Shells table as
P8-S2's E1 and E5 ruled it. A hook's test-run runs through the shell the agent would use, on
macOS, Linux and Windows, under Plan 8's rules; 0.11.0's `TEXT_NO_WINDOWS_RUN` goes. `run_with`
is already compiled and tested on Windows (`config_run_windows.rs` runs it through `cmd.exe`
since 0.11.0's last fix); only the shell choice, `hook_run_with` on Windows and the job object are
new.

## Files

- Modify: `app/src-tauri/src/config/run.rs` (and `TEXT_NO_WINDOWS_RUN`, which P8-T14 moved there,
  removed)
- Tests: new `app/src-tauri/tests/config_run_shells.rs` (every system); extend
  `app/src-tauri/tests/config_run_windows.rs` (`#![cfg(windows)]`, run on the hosted Windows
  runner), keeping its three tests (masking, exit 2 and the limit through `cmd.exe`, with the
  `label` P8-T14 added). The test author deletes lane B's stub test,
  `app/src-tauri/tests/config_stubs_8b_b.rs`, and the `#[cfg(windows)]` test of
  `app/src-tauri/tests/config_run.rs` that expects `TEXT_NO_WINDOWS_RUN` (lane B owns that block
  from P8-T14 on), in the `test(P8-T17)` commit
- Changelog: `changelog.d/config-windows-test-runs.added.md` ("Hooks can be test-run on Windows,
  through the shell the agent uses.")

## Behaviour

- **`hook_shell(env, kind)`.** From the agent host's environment `env` (never the process's):
  - macOS and Linux (P8-S2's E1): `Default` and `Bash` are `/bin/sh` with `["-c"]`, label
    `/bin/sh`, as the agent runs both; `PowerShell` is `pwsh`, else `powershell`, found on `env`'s
    `PATH` by `peroun_paths::find_program`, with `["-NoProfile", "-NonInteractive",
    "-ExecutionPolicy", "Bypass", "-Command"]` and the command followed by `"\n; if (-not $?) { if
    ($LASTEXITCODE -eq 2) { exit 2 } }"` as the last argument, label the program's file name;
    `TEXT_NO_SHELL` when neither is found. No kind is refused, so this task removes the stub's
    `TEXT_SHELL_REFUSED` answer and the constant's last use.
  - Windows: `Bash`, and `Default` when `git`'s `bash.exe` is found: `CLAUDE_CODE_GIT_BASH_PATH`
    when it is an absolute path to an existing file; else, for the first `git.exe` on `PATH`
    (`peroun_paths::find_program_as(&["git"], path, &[".exe".into()])`, folder and file names
    matched without regard to case, never `PATHEXT`), the `bash.exe` E1 found the agent derives from
    it
    (for example `<git>\..\..\bin\bash.exe`); else `Git\bin\bash.exe` under `ProgramFiles`, then
    under `ProgramFiles(x86)`, from `env` (the two folders the bundled library names); with
    `["-c"]`; label `bash.exe`. `PowerShell`, and `Default` without `git`:
    `pwsh.exe` on `PATH` (`peroun_paths::find_program_as(&["pwsh"], path, &[".exe".into()])`,
    absolute `PATH` folders only, never `PATHEXT`), else `PowerShell\7\pwsh.exe`, then
    `PowerShell\7-preview\pwsh.exe` under `ProgramFiles`, then
    `System32\WindowsPowerShell\v1.0\powershell.exe` under `SystemRoot`, with the Unix arguments
    and suffix; label the file name. The hosted runner's P8-S2 test confirms this order and these
    arguments; a different answer is amended here before this task's tests are written.
    `TEXT_NO_SHELL` when none is found.
- **`hook_run_with`** asks `hook.run_shell()` (P8-T15's rule), then `hook_shell(deps.env, kind)`,
  then `deps.consent.confirm_run(command, &shell.program.to_string_lossy())` (the full path, so the
  dialog shows exactly which file runs), then runs, and answers `HookRun.shell` = `shell.label`
  (the short name). On Windows the run's environment is `run_vars` with every name
  compared without regard to case (`Path` and `PATH` are one).
- **Windows run.** `spawn` keeps `CREATE_NO_WINDOW`; right after the start the child is assigned to
  a `peroun_winproc::Job::kill_on_close()` job. At the limit `stop` terminates the job, then calls
  `guard::kill_tree(pid)`, then waits for the child; after a normal exit `end_group` terminates the
  job the same way, so a grandchild left behind ends with it. The job is closed when the run ends.
  A job that cannot be made or assigned falls back to Plan 8's `kill_tree` alone and the run goes
  on. The scratch folder, the sample on standard input, `CLAUDE_PROJECT_DIR`, the output caps,
  `RUN_KILL_GRACE` and the one-at-a-time lock are Plan 8's, unchanged.
- **Unix** is unchanged except the shell choice for `Bash` and `PowerShell`.

## Interfaces

Copied verbatim from P8-T14 and Plan 8's P8-T06:

```rust
pub struct Shell { pub program: PathBuf, pub args: Vec<String>, pub label: String }
pub fn hook_shell(env: &Env, kind: HookShell) -> Result<Shell, &'static str>;
pub fn run_vars(source: &[(String, String)]) -> Vec<(String, String)>;
pub struct RunInput<'a> { pub command: &'a str, pub event: &'a str, pub sample: &'a str,
    pub vars: Vec<(String, String)>, pub mask: Vec<String>, pub shell: &'a Shell,
    pub temp: &'a Path, pub limit: Duration }
pub fn run_with(input: RunInput<'_>) -> Result<HookRun, String>;
pub fn hook_run_with(deps: &ConfigDeps<'_>, temp: &Path, hook_id: &str, sample: &str)
    -> Result<Option<HookRun>, String>;
pub fn run_text(command: &str, shell: &str) -> String;                    // config::confirm
pub trait Consent: Send + Sync { /* Plan 8's */
    fn confirm_run(&self, command: &str, shell: &str) -> bool; }          // config/types.rs
impl Hook { pub fn run_shell(&self) -> Result<HookShell, &'static str>; }  // peroun_config
pub enum HookShell { Default, Bash, PowerShell }
pub struct HookRun { pub code: Option<i32>, pub timed_out: bool, pub ms: u64, pub stdout: String,
    pub stderr: String, pub stdout_cut: u64, pub stderr_cut: u64, pub outcome: RunOutcome,
    pub decision: Option<String>, pub still_open: bool, pub shell: String }  // config/types.rs
impl Job { pub fn kill_on_close() -> io::Result<Job>; pub fn assign(&self, pid: u32)
    -> io::Result<()>; pub fn terminate(&self) -> io::Result<()>; }   // peroun_winproc (Windows)
```

## Tests

Every test builds its own `Env` with a temporary `PATH`, home and the variables it names; none
reads the process's environment. Tests of the choice only (which file `hook_shell` answers) use
empty placeholder files named `bash.exe`, `git.exe` or `pwsh.exe` in temporary folders and never
run them. Tests that run a hook through `bash.exe` use the hosted runner's own Git for Windows,
found at `<ProgramFiles>\Git\bin\bash.exe` from the runner's `ProgramFiles` and named in the
test's `Env` (a copied `bash.exe` cannot start without the runtime files beside it); they are the
only tests that read a real `git` install, and only on the runner.

- `unix_shells_follow_the_probe` (`config_run_shells.rs`, `#[cfg(unix)]`): `Default` is `/bin/sh
  -c`; `Bash` with a fake `bash` script first on the test `PATH` is still `/bin/sh -c` and a hook
  that prints `$0` prints `/bin/sh`; `PowerShell` with a fake `pwsh` and a fake `powershell` on the
  `PATH` is the `pwsh` one with the arguments and suffix above, with only `powershell` that one.
- `no_shell_found_says_so`: an empty `PATH` answers `TEXT_NO_SHELL` for `Bash`, and
  `hook_run_with` answers it before any confirmation is asked.
- `run_answers_name_the_shell`: a run's `HookRun.shell` is the label, and the fake `Consent`'s
  `confirm_run` received the program's full path (for `Bash`, `/bin/sh`; for `PowerShell`, the
  fake `pwsh`'s absolute path).
- `windows_git_bash_from_the_variable` (added to `config_run_windows.rs`, the hosted Windows
  runner): a placeholder `bash.exe` named by `CLAUDE_CODE_GIT_BASH_PATH` is chosen over one on
  `PATH`; a relative or missing value is skipped. With the variable naming the runner's
  `<ProgramFiles>\Git\bin\bash.exe`, a run of `exit 2` answers `blocks` and the confirmation
  receives that full path.
- `windows_git_bash_from_git_on_path`: with no variable, a temporary `git.exe` in a folder laid
  out as E1 records, on `PATH` (as `Path` in any case), gives its `bash.exe`.
- `windows_git_bash_from_the_install_folders`: with neither, a `bash.exe` under a temporary
  `ProgramFiles` in E1's layout is found; with none, `Default` falls back to `pwsh`.
- `windows_powershell_without_git`: `Default` without `git` and `PowerShell` answer `pwsh.exe` from
  `PATH`, else E1's fallback under `SystemRoot`.
- `windows_powershell_arguments`: the arguments equal E1's, and a run of `exit 2` through
  `pwsh` answers `blocks`.
- `windows_runs_end_their_tree`: a hook that starts a child that sleeps 60 s and exits; after the
  run (within 10 s) the child is gone; and a hook that sleeps past a 2 s limit is stopped with its
  child.
- `windows_runs_clean_the_environment_in_any_case`: `ssh_auth_sock`, `Anthropic_Api_Key` and a
  profile variable in mixed case are not in the child's environment (it prints `set`); `Path`
  and `HOME` stay, as `run_vars` keeps them.
- `windows_runs_stop_at_the_limit`: `timedOut`, no code, the duration under the limit plus 10 s.
- `windows_runs_use_a_scratch_folder`: the working folder is a new `hook-run-…` folder under the
  given temp folder, removed after, and `CLAUDE_PROJECT_DIR` names it.
- Kept: `a_command_runs_through_the_given_shell`, `exit_two_blocks_and_values_are_masked` and
  `a_slow_command_is_stopped_at_its_limit`, as 0.11.0 wrote them but for `label`.
- Test support: the `test(P8-T17)` commit deletes `app/src-tauri/tests/config_stubs_8b_b.rs` and
  `config_run.rs`'s `TEXT_NO_WINDOWS_RUN` test.

## Steps

- [ ] Test author (blind): the tests above, from this file, the spec and P8-S2's E1 and E5 rows.
- [ ] Implement until green; `cargo xtask check`; `cargo xtask windows-check`; the Windows tests on
  the hosted runner through a `ci/` branch the orchestrator pushes, their result recorded in this
  file.
- [ ] Commits `test(P8-T17): …` and `feat(P8-T17): …`; review; set this task `done`.
