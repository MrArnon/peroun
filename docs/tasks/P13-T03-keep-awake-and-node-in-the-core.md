---
id: P13-T03
title: "Keep-awake and Node in the core"
plan: plan-13-release-1-3-0
status: planned
depends_on: [P13-T02]
test_commit: null
feat_commit: null
---

# P13-T03: Keep-awake and Node in the core

Lane A, branch `lane/p13-a` from `lane/p13-int` after P13-T02's merge. Spec K1–K3, N1–N4, L2;
Limits; Decisions 2, 3, 6–8; the probe's amendments. Runs on the hosted runners (`ci/p13-a`)
before its merge.

## Files

- Modify: `app/src-tauri/src/power.rs` (the stub becomes the state and the three system
  backends), `app/src-tauri/src/node_check.rs`, `crates/peroun-paths/src/node.rs`,
  `crates/peroun-paths/src/shell.rs` (`find_node` calls `node::discover`; L2's kept read),
  `crates/peroun-git/src/step.rs` (the cancel-aware wait), `app/src-tauri/Cargo.toml` (the
  `windows` crate's `Win32_System_Power` feature), `packaging/homebrew/peroun.rb.tmpl`,
  `packaging/scoop/peroun.json.tmpl`, `packaging/winget/Peroun.Peroun.installer.yaml.tmpl`,
  `app/src-tauri/tauri.conf.json` (`bundle.linux.deb.recommends`, `bundle.linux.rpm.recommends`
  only); xtask's template renderer only if a test needs it
- Changelog: `changelog.d/keep-awake-core.added.md`, `changelog.d/node-guide-core.added.md`,
  `changelog.d/login-read-once.fixed.md`

## Behaviour

- **Power.** `PowerState` counts work as `chat_running(n) + activity.working(kind terminal) +
  activity.continues`; with `keep_awake` on and work above 0 it calls `backend.hold(!display_sleep)`
  once; when work reaches 0 it waits the 2,000 ms settle on `tick` (by the injected clock), then
  `release()`. A `configure` change re-holds with the new display flag or releases. `view`:
  `held`, `working`, `note` ("Keeping awake needs systemd-inhibit, which was not found." on Linux
  without it; `None` otherwise). Each change of `view` emits `POWER_EVENT`. A `hold` error keeps
  `held: false` and puts the error's text in `note`.
- **macOS backend**: `IOPMAssertionCreateWithName` with `kIOPMAssertionLevelOn` and the reason
  "AI sessions are working", one assertion for sleep and, when asked, one for display; released
  with `IOPMAssertionRelease`. `extern "C"` to IOKit and CoreFoundation, `#[cfg(target_os =
  "macos")]`.
- **Windows backend**: a thread `peroun-keep-awake` started on `hold`, calling
  `SetThreadExecutionState(ES_CONTINUOUS | ES_SYSTEM_REQUIRED [| ES_DISPLAY_REQUIRED])`, parked
  until `release`, then `SetThreadExecutionState(ES_CONTINUOUS)` and the thread ends.
- **Linux backend**: `systemd-inhibit` found on the programs PATH; `hold` spawns it as the spec's
  K2 line in its own process group; `release` and `Drop` kill the group and reap it.
- **Node.** `node::node_dirs` lists the spec's N1 folders per `env.os`, each only when its base
  variable or home is set; `discover` walks PATH then those; `parse_version` accepts
  `v22.12.0\n` (and no `v`), refuses anything else; `end_of_life` is N3's table; `grade` per N2
  (`found` with `None` version is `Unreadable`). `node_status(recheck)` runs `<node> --version`
  with a 3 s time-out and the programs PATH, no shell; `recheck` reads a fresh login shell (5 s)
  and, when the host's sidecar is not running, replaces its Node program.
- **L2.** `start_programs_path` keeps the whole `LoginShell`; `with_login_shell` waits for that
  read up to its own timeout and uses it, reading a new one only when none was started or it
  failed. `use_programs_path_until(command, wait, cancelled: &dyn Fn() -> bool) -> bool` checks
  every 100 ms; `step.rs` uses it and returns `cancelled: true` at once.
- **Packages** as spec N4, word for word.

## Tests

`app/src-tauri/tests/power_state.rs` (a fake `PowerBackend` recording `hold(display)` and
`release`, a manual clock):

- `work_holds_once`: `chat_running(1)` then an activity with one terminal working: one `hold(false)`.
- `the_last_end_releases_after_the_settle`: work to 0; `tick` at +1,999 ms: no release; at
  +2,000 ms: one `release`.
- `a_new_turn_inside_the_settle_keeps_the_hold`: end, then a start at +1,000 ms: no release, no
  second `hold`.
- `switch_off_releases_and_blocks`: `configure(false, true)` while held: `release`; new work:
  no `hold`.
- `display_flag_reholds`: held with display sleep; `configure(true, false)`: `release` then
  `hold(true)`.
- `continues_count_as_work`: an activity with one continue only holds.
- `waiting_does_not_count`: an activity with one waiting session only does not hold.
- `a_hold_error_is_noted`: the fake's `hold` fails "fake refusal": `view().held` false, note
  "fake refusal".
- `release_all_at_exit`: held, `release_all`: one `release`; later ticks do nothing.
- `the_view_is_emitted_on_change`: a recording emitter sees `held` true then false, nothing
  between.

`app/src-tauri/tests/power_linux.rs` (`#[cfg(target_os = "linux")]`, a fake `systemd-inhibit`
script on a temporary PATH that writes its pid and arguments and sleeps): hold writes the
arguments of K2; release leaves no live pid within 5 s; no script on PATH gives the note.
`app/src-tauri/tests/power_windows.rs` (`#[cfg(windows)]`, hosted runner): hold then release
twice on the real backend returns no error and ends the `peroun-keep-awake` thread within 5 s
(the thread list by name).
`crates/peroun-paths/tests/node_discovery.rs`:

- `node_on_path_first`, `nvm_newest_version_wins` (v20.1.0, v22.12.0, v9.0.0),
  `volta_mise_asdf_nodenv_fnm_n_are_looked_in` (one fixture home each),
  `windows_folders_are_looked_in` (ProgramFiles, NVM_SYMLINK, LOCALAPPDATA Volta, scoop shims),
  `nothing_found_lists_the_folders` (`node_dirs` non-empty, `discover` `None`).

`crates/peroun-paths/tests/node_grade.rs`:

- `parse_version_accepts_v_and_plain`, `parse_version_refuses_noise` ("", "node", "v22",
  "v22.1.x"); `end_of_life_table` (each N3 row, 27 → None); `grade_cases`: 20.11.1 on
  2027-01-01 → `TooOld`; 22.12.0 on 2027-01-01 → `EndingSoon`; 22.12.0 on 2027-05-01 →
  `PastEndOfLife`; 24.1.0 → `Ok`; not found → `Missing`; found, no version → `Unreadable`.

`app/src-tauri/tests/node_status.rs`: a fake `node` script printing `v20.11.1` gives `tooOld`
with its path; one that sleeps 10 s gives `unreadable` within 5 s; one printing nothing
`unreadable`.
`crates/peroun-paths/tests/login_read_once.rs`: a fake login shell that appends to a count file:
`start_programs_path` then two `with_login_shell` calls run it once.
`crates/peroun-git/tests/step_cancel_wait.rs`: the login read hangs (a fake shell sleeping 30 s);
a step cancelled 200 ms after start returns `cancelled: true` within 1 s.
`xtask/tests/packaging_templates.rs`: the rendered cask holds `depends_on macos: :sonoma` and
`depends_on formula: "node"` and no `">= :sonoma"`; Scoop `depends` is `main/nodejs-lts` and no
`suggest`; winget lists `OpenJS.NodeJS.LTS` after the WebView2 runtime; `tauri.conf.json`'s deb
and rpm recommend `nodejs (>= 22)` and `nodejs >= 22`.

## Gate

`cargo xtask check --fast`; clippy; `cargo xtask windows-check`; the targeted tests; the hosted
run on `ci/p13-a`. No real sleep hold in any lane test.
