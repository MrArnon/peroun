---
id: P13-T03
title: "Keep-awake and Node in the core"
plan: plan-13-release-1-3-0
status: done
depends_on: [P13-S1, P13-T02, P13-T07]
test_commit: fd3b5ddbc74532412c23e40ad26a2a289f3e0351
feat_commit: dfada0ca803fe5adb6e623063607aa879d72c488
---

# P13-T03: Keep-awake and Node in the core

Lane A, branch `lane/p13-a` from `lane/p13-int` after the merges of P13-T02 and P13-T07 and the
spec's "From the probe" amendments. Spec K1–K3, N1–N4, L2; Limits; Decisions 2, 3, 6–8; Amendments
DR-*. Runs on
the hosted runners (`ci/p13-a`) before its merge.

## Files

- Modify: `app/src-tauri/src/power.rs` (the state and the three system backends),
  `app/src-tauri/src/node_check.rs`, `crates/peroun-paths/src/node.rs`,
  `crates/peroun-paths/src/shell.rs` (`find_node`
  calls `node::discover`; L2), `crates/peroun-git/src/step.rs` (the cancel-aware wait),
  `app/src-tauri/Cargo.toml` (the `windows` crate's `Win32_System_Power` feature),
  `packaging/homebrew/peroun.rb.tmpl`, `packaging/scoop/peroun.json.tmpl`,
  `packaging/winget/Peroun.Peroun.installer.yaml.tmpl`, `app/src-tauri/tauri.conf.json`
  (`bundle.linux.deb.recommends`, `bundle.linux.rpm.recommends` only)
- Changelog: `changelog.d/keep-awake-core.added.md`, `changelog.d/node-guide-core.added.md`,
  `changelog.d/login-read-once.fixed.md`

## Behaviour

- **Power.** Work = `chat_running(n)` + the union report's sessions with kind `terminal` and
  state `working` + those with state `continue` (a report's `chat` entries are not counted; the
  core's own count covers them). With the report's `keep_awake` on and work above 0, one
  `backend.hold(!display_sleep)`. When work reaches 0, the release follows the 2,000 ms settle,
  checked on each 250 ms `tick` by the injected clock (2,000 to 2,250 ms). A switch change in a
  report re-holds with the new display flag or releases. `view()`: `held`, `working`, `note` =
  the backend's `note()` at rest, or a failed `hold`'s text. Each change of `view` calls `emit`
  once. Before any report the switches read on.
- **macOS backend**: each assertion type's CFString built from its literal
  ("PreventUserIdleSystemSleep", "PreventUserIdleDisplaySleep"), the reason "AI sessions are
  working", `IOPMAssertionCreateWithName` with level on, its IOReturn checked, the strings
  released; `IOPMAssertionRelease` on release. `extern "C"`, `#[cfg(target_os = "macos")]`.
- **Windows backend**: a thread `peroun-keep-awake` started on `hold`, calling
  `SetThreadExecutionState(ES_CONTINUOUS | ES_SYSTEM_REQUIRED [| ES_DISPLAY_REQUIRED])`, parked
  until `release`, then `SetThreadExecutionState(ES_CONTINUOUS)`; the thread ends. Constants (PR4):
  `ES_CONTINUOUS = 0x8000_0000`, `ES_SYSTEM_REQUIRED = 1`, `ES_DISPLAY_REQUIRED = 2`; a return of
  0 is a failure, its text the note.
  `keep_awake_thread_alive()` reports it.
- **Linux backend**: `systemd-inhibit` looked for in `/usr/bin`, `/bin`, then absolute PATH
  folders only; `hold` spawns `systemd-inhibit [--no-ask-password] --what=idle --who=Peroun
  --why="AI sessions are working" --mode=block cat` (the flag only when `systemd-inhibit --help`,
  read once, lists it: systemd 257 and later, PR3) with stdin a pipe Peroun holds, stdout and
  stderr null, in its own process group. `release` and `Drop` close the pipe and reap it; if
  Peroun dies, the closed pipe ends `cat` and the inhibitor. Not found: `note()` gives K4's
  text. A refusal is the note, never a prompt; a child that exits within the 2,000 ms settle (no
  logind
  or bus: "Failed to connect to bus", exit 1) is no hold, its first stderr line the note.
- **Node.** `node_dirs(env)` lists the spec's N1 folders (as amended by PR7 and PR8) per `env.os`:
  each manager's variable first, then its documented default; mise by its newest
  `installs/node/*/bin`, never its shims; each only when its base
  variable or home is set and the result is absolute; `discover(env)` walks PATH's absolute
  entries, then those folders (relative, empty and `.` entries skipped); `parse_version`
  accepts `v22.12.0\n`, `22.12.0`, and a `-nightly…` or `-rc.N` suffix after the patch (PR9),
  refuses anything else; `end_of_life` is N3's table;
  `grade(version, found, today)` per N2 (`found` with no version is `Unreadable`).
  `status_of(path, timeout, today)` runs `<path> --version` with the timeout, the programs PATH,
  a fresh empty temporary folder as its current folder and the sidecar's loader variables
  removed, no shell. `node_status(recheck)` uses 3 s and today's date; `recheck` reads a fresh
  login shell (5 s), rediscovers, and calls `AgentState::set_node` with what it found.
- **L2.** `start_programs_path` keeps the whole `LoginShell` (states: not started, reading,
  read, failed, skipped for a terminal launch). `with_login_shell(env, ..)` waits up to its own
  timeout and uses the kept read only when `env`'s `SHELL`, `HOME`, `PATH` and `os` equal the
  launch env's; otherwise it reads afresh. `use_programs_path_until(command, wait, cancelled:
  &dyn Fn() -> bool) -> bool` checks every 100 ms; `step.rs` uses it and returns
  `cancelled: true` at once.
- **Packages** as spec N4, word for word.

## Tests

`app/src-tauri/tests/power_state.rs` (a fake `PowerBackend` recording `hold(display)` and
`release` and returning a set `note`; a manual clock; a recording `emit`):

- `work_holds_once`: `chat_running(1)`, then a report with one terminal `working`: one
  `hold(false)`.
- `the_last_end_releases_after_the_settle`: work to 0; ticks to +1,750 ms: no release; at
  +2,250 ms: one `release`.
- `a_new_turn_inside_the_settle_keeps_the_hold`: end, start at +1,000 ms: no release, no second
  `hold`.
- `switch_off_releases_and_blocks`: a report with `keep_awake: false` while held: `release`;
  new work: no `hold`.
- `display_flag_reholds`: held with `display_sleep: true`; a report with `false`: `release`,
  then `hold(true)`.
- `continues_count_as_work`; `waiting_does_not_count`;
  `a_chat_entry_is_not_counted_twice` (a report's `chat` `working` entry beside
  `chat_running(1)`: `view().working` 1).
- `the_backend_note_shows_at_rest`: the fake's `note()` "fake note" is `view().note`.
- `a_hold_error_is_noted`: `hold` fails "fake refusal": `held` false, note "fake refusal".
- `release_all_at_exit`: one `release`; later ticks do nothing.
- `the_view_is_emitted_on_change`: `emit` sees `held` true then false, nothing between.

`app/src-tauri/tests/power_linux.rs` (`#![cfg(target_os = "linux")]`; a fake `systemd-inhibit`
script first on a temporary PATH that writes its pid and arguments, then reads stdin to end):

- `hold_passes_the_arguments`: with a fake whose `--help` lists `--no-ask-password`, the
  recorded arguments are K2's with it first; with a fake whose `--help` does not, the same
  without it.
- `an_early_exit_is_no_hold`: a fake that prints "Failed to connect to bus" to stderr and exits 1:
  `view().held` false after the settle, the note that line.
- `release_ends_it`: no live pid within 5 s.
- `the_hold_ends_when_peroun_dies`: a helper process (the test binary re-run in a helper mode)
  holds, is killed with SIGKILL; the fake's pid is gone within 5 s.
- `missing_inhibit_gives_the_note`.

`app/src-tauri/tests/power_windows.rs` (`#![cfg(windows)]`, hosted runner): the real backend's
hold then release, twice: no error, and `keep_awake_thread_alive()` false within 5 s of each
release.

`crates/peroun-paths/tests/node_discovery.rs`: `node_on_path_first`;
`nvm_newest_version_wins` (v20.1.0, v22.12.0, v9.0.0); `nvm_dir_and_xdg_config_are_read`
(`NVM_DIR`; then `XDG_CONFIG_HOME/nvm`); `each_manager_folder_is_looked_in` (volta, asdf, nodenv,
fnm under `FNM_DIR`, `XDG_DATA_HOME/fnm` and the default root, n under `N_PREFIX` and `~/n`: one
fixture home each); `mise_is_read_behind_its_shims` (a `node` in `shims/` and in
`installs/node/22.12.0/bin`: the second is found, the shim never); `linux_usr_local_bin`;
`windows_folders_are_looked_in`
(`ProgramFiles`, `NVM_SYMLINK`, `LOCALAPPDATA` Volta, Scoop's `apps\nodejs-lts\current` under
`SCOOP` and the default, as `Os::Windows` with fixture paths; a `node.exe` in `scoop\shims` is not
looked for); `a_relative_path_entry_is_skipped` (a `node` in the test's current folder; PATH holds
`.`
and an empty entry: not found); `a_relative_variable_is_skipped` (`N_PREFIX=rel`);
`nothing_found_lists_the_folders`.

`crates/peroun-paths/tests/node_grade.rs`: `parse_version_accepts_v_and_plain`;
`parse_version_accepts_suffixes` (`v27.0.0-nightly20270101abc`, `v26.0.0-rc.1`);
`parse_version_refuses_noise` ("", "node", "v22", "v22.1.x"); `end_of_life_table` (each N3 row;
27 → `None`); `grade_cases`: 20.11.1 on 2027-01-01 `TooOld`; 22.12.0 on 2027-01-01
`EndingSoon`; 22.12.0 on 2027-05-01 `PastEndOfLife`; 24.1.0 `Ok`; not found `Missing`; found
with no version `Unreadable`.

`app/src-tauri/tests/node_status.rs` (`#![cfg(unix)]`, fake `node` scripts):
`an_old_node_is_too_old` (`v20.11.1`, its path); `a_hanging_node_is_unreadable_in_time` (sleeps
30 s; `status_of` with 3 s returns within 6 s); `an_empty_answer_is_unreadable`;
`it_runs_in_an_empty_folder_without_loader_vars` (the script writes its `pwd` and `NODE_OPTIONS`;
the test seeds `NODE_OPTIONS`: an empty fresh folder, the variable unset).

`crates/peroun-paths/tests/login_read_once.rs` (`#![cfg(unix)]`, a fake login shell counting its
runs in a file): `the_launch_read_is_reused` (start, then two `with_login_shell` calls with the
launch env: one run); `another_env_reads_afresh` (another `SHELL`: a second run).

`crates/peroun-git/tests/step_cancel_wait.rs` (`#![cfg(unix)]`): the launch read hangs (a fake
shell sleeping 30 s); a step cancelled 200 ms after it starts returns `cancelled: true` within
3 s.

`xtask/tests/packaging_templates.rs` (reads the templates and `tauri.conf.json` as text): the
cask holds `depends_on formula: "node"` on the line before `depends_on macos: :sonoma`, and no
`">= :sonoma"`;
Scoop's `depends` is `main/nodejs-lts`, no `suggest`; winget lists `OpenJS.NodeJS.LTS` after the
WebView2 runtime; deb and rpm recommend `nodejs (>= 22)` and `nodejs >= 22`.

## Gate

`cargo xtask check --fast`; clippy; `cargo xtask windows-check`; the targeted tests; the hosted
run on `ci/p13-a`. No real sleep hold on the owner's machine.
