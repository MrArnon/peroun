---
id: P12-T07
title: "The login PATH for every program"
plan: plan-12-release-1-2-0
status: todo
depends_on: []
test_commit: null
feat_commit: null
---

# P12-T07: The login PATH for every program

Lane E, branch `lane/p12-e` from `lane/p12-int`. Spec: Amendments, "From the owner's second
check" L1 to L4. One agent writes the failing tests first and then the fix; an independent review
follows.

## Files

- Modify: `crates/peroun-paths/src/shell.rs` (the launch's read), `crates/peroun-git/src/run.rs`,
  `crates/peroun-git/src/step.rs`, `crates/peroun-git/src/grep.rs`,
  `crates/peroun-git/src/worktree.rs`, `crates/peroun-git/Cargo.toml`,
  `crates/peroun-pty/src/lib.rs`, `app/src-tauri/src/lib.rs` (one line in `setup`)
- Tests: new `crates/peroun-paths/tests/programs_path.rs`,
  `crates/peroun-paths/tests/programs_path_windows.rs`,
  `crates/peroun-git/tests/login_path_hooks*.rs`, `crates/peroun-git/tests/login_support/`,
  `crates/peroun-pty/tests/login_path.rs`
- Changelog: `changelog.d/login-path-for-programs.fixed.md`

## Behaviour

- **L1.** Once per launch, on its own thread and bounded by the 5-second probe timeout, Peroun
  reads the login shell's PATH (the probe agent runs already use). The PATH for the programs it
  starts is the login shell's, then the inherited folders it lacks.
- **L2.** Git, and so its hooks, filters and helpers, runs with that PATH: a step that may run
  hooks (commit, push, pull, switching or creating a branch, the worktree commands) waits for the
  read, up to 10 seconds; other git commands take what has been read so far and never wait. A
  terminal tab whose program is not a login shell, and whose spec names no PATH, gets it too; a
  login shell reads its own.
- **L3.** Launched from a terminal (`TERM` set and not `dumb`), every program keeps the
  terminal's PATH. A login shell that fails, prints no PATH or runs past the timeout keeps the
  inherited PATH, as before. Windows reads nothing and changes nothing.
- **L4.** The PATH is set on each program Peroun starts, never in Peroun's own environment; a
  program whose caller sets its own PATH (agent runs, language servers) keeps it.

## Tests

- `programs_path.rs`: a launch from the Dock gets the login PATH first, then the inherited
  folders it lacks; `TERM=xterm-256color` keeps the inherited PATH and `TERM=dumb` does not; a
  failing, missing or hanging login shell keeps it, the hanging one given up within its timeout;
  `Os::Windows` keeps it.
- `programs_path_windows.rs` (Windows only): starting the read changes nothing and gives a
  command no PATH.
- `login_path_hooks.rs`: a commit whose pre-commit hook runs a tool that only the fake login
  shell's PATH holds succeeds and prints the tool's line.
- `login_path_hooks_terminal.rs`: the same hook after a launch from a terminal fails as before.
- `login_path_hooks_unread.rs`: the same hook with a failing login shell fails as before.
- `peroun-pty/tests/login_path.rs`: a terminal program that is not a login shell finds the tool.

Every test uses a fake login shell, a temporary home and the git sandbox's own configuration and
hooks; none runs the owner's shell, home, git configuration or hooks.

## Gate

`cargo xtask check --fast`; `cargo clippy --workspace --all-targets -- -D warnings`; targeted
`cargo nextest run`; `cargo xtask windows-check`.
