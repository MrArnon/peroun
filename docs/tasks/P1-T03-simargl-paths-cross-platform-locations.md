---
id: P1-T03
title: "simargl-paths — cross-platform locations"
plan: plan-1-foundation
status: in-progress
depends_on: [P1-T02]
test_commit: 5d35125
feat_commit: null
---

# P1-T03: simargl-paths — cross-platform locations

**Files:** `crates/simargl-paths/src/lib.rs`; Test: `crates/simargl-paths/tests/paths.rs`

**Interfaces (Produces):**

```rust
pub enum Os { Macos, Windows, Linux }
pub struct Env { pub os: Os, pub home: PathBuf, pub vars: HashMap<String, String>, pub path: Vec<PathBuf> }
impl Env { pub fn current() -> Env }
pub fn claude_home(env: &Env) -> PathBuf
pub fn projects_dir(env: &Env) -> PathBuf
pub fn find_claude(env: &Env) -> Option<PathBuf>
```

**Behaviour:** `claude_home` = `CLAUDE_CONFIG_DIR` if set and non-empty, else `home/.claude`.
`projects_dir` = `claude_home/projects`. `find_claude` searches `path` in order for `claude`
(Windows: `claude.exe`, then `claude.cmd`), then `home/.local/bin/<same names>`; a candidate must be
a regular file, and on Unix executable.

**Tests:** `claude_home_defaults_to_home_dot_claude`, `claude_home_honours_claude_config_dir`,
`empty_claude_config_dir_is_ignored`, `projects_dir_is_under_claude_home`,
`find_claude_first_path_entry_wins`, `find_claude_windows_prefers_exe_over_cmd`,
`find_claude_falls_back_to_local_bin`, `find_claude_skips_non_executable_on_unix` (`#[cfg(unix)]`),
`find_claude_returns_none_when_absent`, `home_with_spaces_and_non_ascii_works`.

- [ ] Blind-test protocol → green → `cargo xtask check` → task file done.
