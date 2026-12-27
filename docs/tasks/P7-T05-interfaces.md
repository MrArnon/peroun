---
id: P7-T05
title: "Interfaces"
plan: plan-7-packaging-and-release
status: done
depends_on: [P6-T13]
test_commit: 87ca0067719204a2329b87ec7372bc6b19d6a84c
feat_commit: e17c13ff32533cd2209f46bce5915bc464c5bdd8
---

# P7-T05: Interfaces

Lane 0, first. Plan: `docs/plans/plan-7-packaging-and-release.md`; spec
`docs/specs/2026-12-29-packaging.md`, sections 1, 4 and Interfaces. It records the workspace's one
`unsafe` exception before the crate exists, adds the crate with its frozen API as stubs, moves the
manifests, names the host's quit waits, and registers the four gate steps and the `apt-repo`
command over stubs, so lanes A to E never edit a shared file. Nothing a user sees changes.

After this task the files the plan's "Frozen after P7-T05" names are frozen.

## Files

- Create: `docs/adr/0017-windows-process-control.md`, `crates/peroun-winproc/Cargo.toml`,
  `crates/peroun-winproc/src/{lib,windows}.rs`, `xtask/src/{references,pins,unsafe_code,brand,apt}.rs`
- Modify: `AGENTS.md` ("Unsafe code"), `docs/adr/README.md` (row 0017),
  `app/src-tauri/Cargo.toml`, `app/src-tauri/src/lib.rs` (one `use` line),
  `app/src-tauri/src/agent/host.rs` (the two constants and their two uses only),
  `crates/peroun-pty/Cargo.toml`, `crates/peroun-pty/src/lib.rs` (one `use` line),
  `xtask/Cargo.toml`, `xtask/src/{lib,main,check}.rs`, `Cargo.lock`, and
  `THIRD_PARTY_NOTICES.md` if `cargo xtask notices` changes it
- Tests: new `crates/peroun-winproc/tests/api.rs`, `app/src-tauri/tests/p7_interfaces.rs` with
  `app/src-tauri/tests/fake-sidecar-slow-stop.mjs`, `xtask/tests/p7_interfaces.rs`
- Modify (tests): `app/src-tauri/tests/agent_host_safety.rs` (the stubborn-sidecar shutdown
  bounds follow `SIDECAR_STOP_GRACE` and `KILL_GRACE`)
- Changelog: none

## Behaviour

- **ADR 0017, "Windows process control"** (MADR, accepted, 2026-12-29). Context: process trees on
  Windows can be ended only by root pid today, start times cost a `powershell.exe` run, and the
  workspace forbids `unsafe` code. Options: keep `taskkill /T` and `powershell.exe`; the
  `windows` bindings the app already uses (their job and process functions are `unsafe fn` too,
  so no `unsafe` is saved); a job-wrapper crate (new third-party code); std's `OwnedHandle` for
  the handles (one more `unsafe` per handle); an own crate over `windows-sys` with a private
  handle type over the integer value (chosen). Decision: spec Decisions 6 to 10, the crate's
  rules (one file, one call per block, `// SAFETY:` on each, owned handles that are neither
  `Clone` nor `Copy`, a job handle that is not inherited, the lint tables below, the `unsafe code`
  step). It states the runtime's nested-job rule from spec Section 1, with the link to the
  system's "Nested jobs" page: `libuv` puts each non-detached child of a `node` process into a job
  that allows silent breakaway, a grandchild then climbs out of every job up the chain that
  permits breakaway, so Peroun's jobs permit none. Consequences: the spec's Windows limits, among
  them that a program asking to break away cannot leave Peroun's job. When its parent runs under
  `node`'s own job (most tools an agent runs), it starts and stays in the job. When its parent is
  directly in Peroun's job (a tab's shell and what that shell starts itself), its start fails with
  access denied, shown only as that program's own error; Peroun logs nothing.
- **AGENTS.md.** "None yet." under "Unsafe code" becomes a table with the columns Crate, Files and
  Reason, and one row: `peroun-winproc`; `crates/peroun-winproc/src/windows.rs`; "Windows job
  objects and process creation times, which no allowlisted crate wraps safely" with a link to ADR
  0017. Files hold paths in code spans, several separated by ", ". The sentence above the table
  says a crate is listed before it is added, and that the `unsafe code` step checks the table.
- **`crates/peroun-winproc/Cargo.toml`**: the workspace's package keys, version `0.9.0`, and
  `windows-sys = { version = "0.61", features = ["Win32_Foundation", "Win32_Security",
  "Win32_System_JobObjects", "Win32_System_Threading"] }` under `[target.'cfg(windows)'.dependencies]`;
  no `[lints] workspace = true`, but its own tables:

  ```toml
  [lints.rust]
  unsafe_code = "deny"
  rust_2018_idioms = { level = "warn", priority = -1 }
  unused_qualifications = "warn"

  [lints.clippy]
  dbg_macro = "warn"
  todo = "warn"
  unimplemented = "warn"
  undocumented_unsafe_blocks = "deny"
  multiple_unsafe_ops_per_block = "deny"
  ```

- **The crate's API** is the spec's, with stub bodies: `filetime_to_unix_ms` answers `None`,
  `open_error_means_gone` `false`, `started` `Started::Unknown`, and every `Job` method
  `Err(io::Error::other("not available yet"))`. `src/windows.rs` starts with
  `#![allow(unsafe_code)]`, is declared `#[cfg(windows)] mod windows;`, and names `windows_sys`
  once (`use windows_sys as _;`) so `cargo-machete` sees the dependency. `Job` holds a private
  owned-handle type; the stub's never makes a system call.
  The type is neither `Clone` nor `Copy`.
  The owned-handle type keeps the raw handle as an integer (`usize`), cast at each call, so `Job`
  is `Send` and `Sync` without an `unsafe impl`.
- **Manifests.** `app/src-tauri/Cargo.toml` drops `windows-sys` and adds `peroun-winproc = { path =
  "../../crates/peroun-winproc" }` under `[target.'cfg(windows)'.dependencies]` (integration tests
  see a normal dependency, so no dev-dependency entry); `app/src-tauri/src/lib.rs`'s
  `#[cfg(windows)] use windows_sys as _;` becomes `#[cfg(windows)] use peroun_winproc as _;`.
  `crates/peroun-pty/Cargo.toml` adds the same entry (path `../peroun-winproc`), and its
  `src/lib.rs` gains `#[cfg(windows)] use peroun_winproc as _;`. `xtask/Cargo.toml` adds `sha2 =
  "0.10"` and `regex = "1"` (1.13.2, already in the lock); `xtask/src/lib.rs` names `regex` once
  (`use regex as _;`), and the line stays after lane D uses the crate: it is harmless, and
  `xtask/src/lib.rs` is frozen, so no later task edits it. `Cargo.lock` gains the workspace crate
  and no third-party package; `cargo deny check` and `cargo xtask notices` stay clean.
- **Host constants.** `app/src-tauri/src/agent/host.rs`: `SHUTDOWN_GRACE` becomes the two public
  constants of the spec, `SIDECAR_STOP_GRACE` (4 s) for the first wait and `KILL_GRACE` (2 s) for
  the second, reachable as `peroun_lib::agent::host::{SIDECAR_STOP_GRACE, KILL_GRACE}`. Nothing
  else in the file changes.
- **xtask.** `lib.rs` declares `pub mod {apt, brand, pins, references, unsafe_code};`, each with
  the spec's items: constants real, `Finding`, `Exception` and `Deb` as declared, every function a
  stub that finds nothing (`Ok(vec![])` or `vec![]`) or, for `apt`, answers
  `Err("not available yet")` (`field` answers `None`, `packages` and `release` the empty string,
  `gzip` an empty vector). `check.rs` gains the steps `references`, `image pins`, `unsafe code`
  and `brand files`, after `notices`, each `fast: true`. The `references` step reads
  `PRIVATE_WORDS_VAR` (unset or empty is `None`), calls `references::step(root, words_file)`,
  prints every line it answers, and fails on `Err` (printing it) or when there is a line after
  the first; the stub `step` answers `Ok(vec!["private words: not set".into()])`. The other three
  call their module's `scan` and fail with one `<path>:<line>: <rule>` line per finding. And
  `pub fn step_names(fast: bool) -> Vec<&'static str>`, the names that a run with
  that flag would run, in order. `main.rs` routes `apt-repo <version> <folder> <out>` and
  `apt-repo <version> <folder> <out> --date <D>` to `apt::write_repo`, and its usage text gains
  `apt-repo <version> <folder> <out> [--date D]` with the line "write the apt repository
  indexes for a release's .deb files".

## Interfaces

The spec's [Interfaces](../specs/2026-12-29-packaging.md#interfaces), exactly.

## Tests

- `crates/peroun-winproc/tests/api.rs`:
  - `winproc_arithmetic_is_declared`: `ERROR_ACCESS_DENIED == 5`, `ERROR_INVALID_PARAMETER ==
    87`, `FILETIME_UNIX_EPOCH == 116_444_736_000_000_000`; `filetime_to_unix_ms(0)` and
    `open_error_means_gone(0)` can be called (their values are lane A's); `Started::At(1) !=
    Started::Gone` and `Started` is `Copy`.
  - `winproc_windows_api_is_declared` (`#[cfg(windows)]`): `started` coerces to `fn(u32) ->
    Started`; `Job::kill_on_close` to `fn() -> io::Result<Job>`; `Job::assign` to `fn(&Job, u32)
    -> io::Result<()>`; `Job::terminate` to `fn(&Job) -> io::Result<()>`; `Job::process_ids` to
    `fn(&Job) -> io::Result<Vec<u32>>`; a generic `fn needs<T: Send + Sync>()` accepts `Job`.
- `app/src-tauri/tests/p7_interfaces.rs`:
  - `host_graces_are_named`: `SIDECAR_STOP_GRACE == Duration::from_secs(4)` and `KILL_GRACE ==
    Duration::from_secs(2)`.
  - `quit_waits_for_a_slow_sidecar_stop` (every system): a new fake sidecar,
    `app/src-tauri/tests/fake-sidecar-slow-stop.mjs`, answers as `fake-sidecar.mjs` does; when
    its standard input ends it waits `FAKE_STOP_DELAY_MS` (2,500), writes `clean` to the file
    named by `FAKE_STOPPED_FILE`, then exits with 0. An `AgentHost` on it starts one default-agent
    session (as `agent_host.rs` does), then `shutdown()`; when `shutdown` returns the file holds
    `clean`. (0.9.0 killed the sidecar after 2 s, so the file was never written.)
- `xtask/tests/p7_interfaces.rs`:
  - `gate_lists_the_new_steps`: `step_names(false)` and `step_names(true)` each hold
    `references`, `image pins`, `unsafe code` and `brand files`; `step_names(false)` holds
    `notices` and `coverage` and `step_names(true)` does not hold `coverage`.
  - `apt_repo_is_a_command`: `CARGO_BIN_EXE_xtask` run with `help` prints a line that starts,
    after spaces, with `apt-repo <version> <folder> <out> [--date D]`.

## Steps

- [ ] ADR 0017, its README row and the AGENTS.md table.
- [ ] Test author: the three test files in a sparse worktree; `test(P7-T05)`.
- [ ] Implementer: the crate, manifests, constants and xtask stubs; `cargo xtask check` and
  `cargo xtask windows-check` green; `feat(P7-T05)`.
- [ ] Orchestrator: after the merge, push `main` as `ci/p7-0`; the hosted runners run
  `winproc_windows_api_is_declared` and `quit_waits_for_a_slow_sidecar_stop` on Windows before
  lane A's branch does.
- [ ] Reviewer: the frozen API matches the spec character for character; no `unsafe` block yet;
  the lock gained no third-party package.
