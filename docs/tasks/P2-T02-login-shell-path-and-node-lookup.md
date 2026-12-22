---
id: P2-T02
title: "Login-shell PATH and Node lookup"
plan: plan-2-chat-and-agents
status: in-progress
depends_on: []
test_commit: 395f69a
feat_commit: null
---

# P2-T02: Login-shell PATH and Node lookup

**Files:** `crates/peroun-paths/src/{lib.rs,shell.rs}`; Tests: `crates/peroun-paths/tests/shell.rs`.

**Interfaces (Produces):**

```rust
pub fn merge_paths(primary: &[PathBuf], extra: &[PathBuf]) -> Vec<PathBuf>;
pub fn parse_shell_path(output: &str, os: Os) -> Vec<PathBuf>;
pub fn login_shell_path(env: &Env, timeout: Duration) -> Option<Vec<PathBuf>>;
pub fn with_login_path(env: Env, timeout: Duration) -> Env;
pub fn find_node(env: &Env) -> Option<PathBuf>;
```

**Behaviour:** On macOS and Linux, `login_shell_path` runs `$SHELL -l -c 'printf "__PEROUN__%s__" "$PATH"'`
(fallback `/bin/zsh` on macOS, `/bin/sh` on Linux) with the timeout, and returns the entries
between the markers; on Windows it returns `None`. `parse_shell_path` finds the marked segment
(ignoring any other output from shell startup files) and splits on `:` (`;` on Windows), dropping
empty entries. `merge_paths` keeps `primary` order, then appends unseen `extra` entries.
`with_login_path` merges the login PATH after the process PATH. `find_node` searches `env.path`
for `node` (`node.exe` on Windows), executable as in `find_claude`.

**Tests:** `parse_marked_segment_ignores_noise`, `parse_windows_separator`, `parse_missing_marker_is_empty`,
`merge_keeps_order_and_dedupes`, `find_node_on_path`, `find_node_windows_exe`,
`login_shell_path_none_on_windows` (`Env` with `os: Windows`), `login_shell_path_times_out`
(`#[cfg(unix)]`, `SHELL` pointing at a script that sleeps 5 s, timeout 200 ms → `None` within 1 s).
