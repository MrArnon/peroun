---
id: P3-T27
title: "Shell terminal"
plan: plan-3c-composer-and-sessions
status: done
depends_on: [P3-T25]
test_commit: 4f9e9c1cdc7da7d7bd0c450d710224f5c3a0128f
feat_commit: 86f5a6c67b8e43f37097f43d59424455053b2d8e
---

# P3-T27: Shell terminal

Lane D, after P3-T25 (it uses `known_folder.rs`). The core opens the user's own shell in a
session's folder through the existing PTY hub.

## Files

- Create: `crates/peroun-paths/src/user_shell.rs`
- Modify: `crates/peroun-paths/src/lib.rs` (the module and its export), `app/src-tauri/src/shell.rs`
  (the stub)
- Tests: `crates/peroun-paths/tests/user_shell.rs`, `app/src-tauri/tests/shell_terminal.rs`
- Changelog: none (P3-T36 describes the feature)

## Behaviour

- **Which shell** (`user_shell`):
  - macOS and Linux: `$SHELL` when it is an absolute path to an executable file, else `/bin/sh`.
    The argument `-l` is added when the program's file name is `bash`, `zsh`, `fish`, `ksh` or
    `tcsh`; no argument otherwise.
  - Windows: the first `pwsh.exe` on the path, else the first `powershell.exe`, else `%ComSpec%`
    when it is an absolute path to an existing file, else `C:\Windows\System32\cmd.exe`. No
    arguments.
- **Where** (`shell_spec`): a given folder must pass `check_known`; none means the home folder. The
  title is "Terminal — <the folder's last component>" (the home folder's own name for none).
- **Environment:** the spec adds no variables; the PTY hub already removes the nested-session
  markers and sets `TERM` and `COLORTERM`. No profile value is ever added.
- `pty_open_shell(cwd, cols, rows)` builds the spec from `Env::current()` and the known folders and
  opens it with `PtyHub::open_command`, answering the pty id. The terminal is listed by `pty_list`
  with its title and an empty `sessionId`, as other command terminals are.

## Interfaces

```rust
// crates/peroun-paths/src/user_shell.rs, exported from the crate root
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ShellProgram { pub program: std::path::PathBuf, pub args: Vec<String> }
pub fn user_shell(env: &Env, is_file: impl Fn(&std::path::Path) -> bool,
    is_executable: impl Fn(&std::path::Path) -> bool) -> ShellProgram;

// app/src-tauri/src/shell.rs
pub fn shell_spec(env: &peroun_paths::Env, cwd: Option<&str>, known: &[std::path::PathBuf],
    cols: u16, rows: u16) -> Result<(peroun_pty::PtySpec, String), String>; // spec and title
```

## Tests

Rust, `crates/peroun-paths/tests/user_shell.rs`, with synthetic `Env` values and predicates:

- `unix_uses_the_shell_variable`: `SHELL=/bin/zsh` → `/bin/zsh`, `["-l"]`; `/usr/local/bin/fish`
  → `["-l"]`; `/opt/bin/xsh` → no arguments.
- `unix_falls_back_to_sh`: `SHELL` missing, `zsh` (relative), or a path that is not executable →
  `/bin/sh`, no arguments.
- `windows_prefers_pwsh`: a path folder holding `pwsh.exe` → it; only `powershell.exe` → that;
  neither, with `COMSPEC` set to an existing file → it; nothing → `C:\Windows\System32\cmd.exe`.

Rust, `app/src-tauri/tests/shell_terminal.rs`:

- `spec_for_a_known_folder`: a known repository → its canonical path as `cwd`, title
  "Terminal — <its name>", the program from `user_shell`.
- `unknown_folder_is_refused`: another folder → "Not a folder Peroun knows".
- `no_folder_means_home`: `None` → the env's home and its name in the title.
- `spec_adds_no_variables`: `spec.env` is empty for every case.
- `shell_starts_in_the_folder` (Unix): with `SHELL=/bin/sh`, `PtyHub::open_command` of the spec,
  `pwd` then `exit` written → the output holds the folder's path.

## Steps

- [ ] Write the tests above in a sparse worktree without implementation sources.
- [ ] Run `cargo nextest run -p peroun-paths --test user_shell` and `cargo nextest run -p peroun
  --test shell_terminal`; they fail. Commit `test(P3-T27): …`.
- [ ] `user_shell.rs`; `shell_spec` and the command.
- [ ] The tests pass; `cargo xtask check`; `cargo xtask windows-check` compiles.
- [ ] `feat(P3-T27): …`.
