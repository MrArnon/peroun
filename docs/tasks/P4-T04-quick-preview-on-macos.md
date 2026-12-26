---
id: P4-T04
title: "Quick preview on macOS"
plan: plan-4-viewers
status: done
depends_on: [P4-T03]
test_commit: 7fe55f88d18fe41d6154249a18e55fa18568ba80
feat_commit: b72a255fbf521b86ba4f2e1b99daeb8a117dcda7
---

# P4-T04: Quick preview on macOS

Lane A, second. On macOS the viewer's header can show any admitted file in the system's quick
preview, through `qlmanage -p` started as an argument list. Other systems have no button and the
command says so.

## Files

- Modify: `app/src-tauri/src/viewer/quicklook.rs` (the stub)
- Tests: `app/src-tauri/tests/quick_look.rs`
- Changelog: `changelog.d/quick-preview.added.md` ("On macOS, the viewer can show a file in the
  system's quick preview (⌘Y).")

## Behaviour

- `viewer_quick_look(id)`: `granted(app, id)`, then on macOS starts `/usr/bin/qlmanage` with the
  arguments `-p` and the canonical absolute path (always starting with `/`, so it never reads as an
  option), standard input, output and error set to null, no shell, in the file's folder.
- One preview at a time: a running preview child is killed and reaped before a new one starts;
  quitting Peroun kills a running one (`QuickLookState`'s `Drop` calls `stop`; `lib.rs`
  is not touched).
- The child is reaped on a background thread when it exits by itself (the user closed the panel),
  so no zombie stays. It may never exit by itself: given a path that no longer exists (a file
  removed after the access check), `qlmanage` waits for ever (P4-S1), so the kill on a new preview
  and on quit is what ends it; nothing waits on the child on the command's thread.
- Other systems: `Err("Quick preview is only on macOS")`; `preview_command` answers `None`.
- Errors: a missing `/usr/bin/qlmanage` answers `"Quick preview is not available"`.

## Interfaces

```rust
pub fn preview_command(path: &Path) -> Option<(PathBuf, Vec<OsString>)>;  // None off macOS
pub fn quick_look_with(state: &QuickLookState, granted: &Granted) -> Result<(), String>;
impl QuickLookState {
    /// Starts `program args…` after stopping the running child; for tests, any program.
    pub fn start_with(&self, program: &Path, args: &[OsString], dir: &Path) -> Result<(), String>;
    pub fn stop(&self);
    pub fn running(&self) -> bool;
    pub fn pid(&self) -> Option<u32>;     // the running child's, for tests
}
```

## Tests

Rust, `app/src-tauri/tests/quick_look.rs`:

- `command_is_an_argument_list` (macOS only): for `/tmp/dir with space/-alpha.docx`,
  `preview_command` answers `/usr/bin/qlmanage` and exactly `["-p", "/tmp/dir with
  space/-alpha.docx"]`.
- `other_systems_have_none` (not macOS): `preview_command` answers `None`.
- `a_second_preview_replaces_the_first` (Unix): `start_with` a `sleep 30` stand-in, then again →
  the first `pid()` no longer runs (`kill -0` fails), `pid()` changed, `running()` is `true`;
  `stop()` → `false` and `pid()` `None`.
- `paths_stay_one_argument` (Unix): `start_with` a script that writes its argument count and
  arguments to a file, with a path holding spaces, quotes and a newline → one argument after `-p`,
  byte for byte.
- `unavailable_elsewhere_says_so` (not macOS): the command's `_with` form answers `"Quick preview
  is only on macOS"`.

## Steps

- [ ] Write the tests above in a sparse worktree; run `cargo nextest run -p peroun --test
  quick_look`; they fail. Commit `test(P4-T04): …`.
- [ ] `preview_command`, the state with `start_with`, `stop` and reaping, the command, `Drop`.
- [ ] The tests pass on macOS and in `cargo xtask linux`; `cargo xtask check` passes.
- [ ] `feat(P4-T04): …`.
