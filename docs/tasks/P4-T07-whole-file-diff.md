---
id: P4-T07
title: "Whole-file diff"
plan: plan-4-viewers
status: done
depends_on: [P4-T02]
test_commit: 94195b56d722544ea6658deec15dd07c72852918
feat_commit: 5f5347ac9137b176d0f9a7fadeabee00ad74e291
---

# P4-T07: Whole-file diff

Lane C. The code viewer shows a file's changes in place and as a diff of the whole file. Both come
from one answer: the Changes view's diff with the whole file as context. Base, rules and limits
are those of `git_file_diff`.

## Files

- Modify: `crates/peroun-git/src/full.rs` (the stub), `crates/peroun-git/src/changes.rs` (the
  context becomes a parameter of its diff; `file_diff` keeps three lines and its answers),
  `app/src-tauri/src/viewer/diff.rs` (the stub)
- Tests: `crates/peroun-git/tests/full_diff.rs`, `app/src-tauri/tests/git_full_diff.rs`
- Changelog: none (P4-T13 describes the change overlay)

## Behaviour

- `file_diff_full(dir, git, path, limits)` answers what `file_diff` answers for the same file,
  except that the context covers the whole file: `-U<MAX_DIFF_LINES + 1>` (`-U20001`). Any file
  with a side longer than that gives a patch over `MAX_DIFF_LINES` lines and answers `tooLarge`
  anyway, so within the limit this context always reaches both ends; it needs no size lookup, and
  the number stays inside git's 32-bit arithmetic on Windows. A changed file within the limit is
  exactly one hunk whose lines are every line of both sides in order.
- A file with no change answers no hunks (status `Modified`, as `file_diff` does); an untracked
  file is one hunk of added lines; a binary file `binary: true`; past 20,000 lines or 2 MiB of
  patch `tooLarge: true`. A renamed file diffs against its old path.
- Every rule of `file_diff` holds: the folder must be a work tree; the path relative, inside the
  folder after `..` and symlinks, literal (no pathspec magic); a path git ignores → `Ignored`
  before anything reads it; `--no-color`, `--no-ext-diff`, `--no-textconv`, `core.fsmonitor=false`,
  `GIT_OPTIONAL_LOCKS=0`, `GIT_TERMINAL_PROMPT=0`, no hooks, the 10 s limit.
- `git_file_diff_full(cwd, path)`: `check_known(cwd, known_folders)`, then `file_diff_full`
  through `with_git`; errors through `git_error_message`; the answer is the Changes view's
  `FileDiff`.

## Interfaces

```rust
// crates/peroun-git/src/full.rs
pub fn file_diff_full(dir: &Path, git: &Path, path: &str, limits: Limits)
    -> Result<FileDiff, GitError>;
// app/src-tauri/src/viewer/diff.rs
pub fn git_file_diff_full_with(cwd: &str, path: &str, known: &[PathBuf], git: &Path)
    -> Result<crate::FileDiff, String>;
```

## Tests

Rust, `crates/peroun-git/tests/full_diff.rs`, on temporary repositories as `changes.rs` does:

- `whole_file_is_one_hunk`: a 30-line file with lines 3 and 20 changed → one hunk; its lines are
  30 new-side lines and 2 removed lines in file order; `oldNo` and `newNo` count up without gaps.
- `unchanged_file_has_no_hunks`: a committed, unchanged file → no hunks, not binary, not too large.
- `empty_tree_base`: in a repository with no commit, a staged file → all lines added.
- `untracked_is_all_added`: an untracked file → one hunk of added lines.
- `renames_keep_the_old_side`: a staged rename with one line changed → the old side's lines come
  from the old path.
- `limits_are_the_changes_limits`: a file of 20,001 changed lines → `too_large`.
- `whole_file_in_a_subfolder`: with `dir` a subfolder of the work tree, a file there that shrank
  from 50 lines to 10 → one hunk with all 50 old and 10 new lines.
- `repository_programs_never_run`: the repository config of P3-T26's test (`core.fsmonitor`,
  `diff.external`, a textconv driver for `*.txt`, all pointing at a marker script) → the marker
  file is never written.
- `ignored_files_are_refused`: a file matched by `.gitignore` → `GitError::Ignored`.
- `crlf_lines`: a CRLF file → lines without `\r`.

Rust, `app/src-tauri/tests/git_full_diff.rs`:

- `full_diff_needs_a_known_folder`: an unknown folder → "Not a folder Peroun knows".
- `paths_must_stay_inside`: `../outside.txt`, an absolute path and a symlink out → refused with
  "This path is outside the folder".
- `dto_matches_git_file_diff`: for a file with one changed line, the `FileDiff` of
  `git_file_diff_full_with` serialises with the same field names and op characters as
  `git_file_diff_with`'s.

## Steps

- [ ] Write the tests above in a sparse worktree; run `cargo nextest run -p peroun-git --test
  full_diff` and `cargo nextest run -p peroun --test git_full_diff`; they fail. Commit
  `test(P4-T07): …`.
- [ ] The context parameter in `changes.rs`; `file_diff_full`; the command.
- [ ] The tests pass, and P3-T26's `changes.rs` tests still pass; `cargo xtask check` passes.
- [ ] `feat(P4-T07): …`.
