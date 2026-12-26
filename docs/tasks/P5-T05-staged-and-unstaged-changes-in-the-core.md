---
id: P5-T05
title: "Staged and unstaged changes in the core"
plan: plan-5-editor
status: done
depends_on: [P5-T02]
test_commit: b9c0ea848634d27c7bd22582724bc2d536c80e08
feat_commit: 95656f61f65eec4221a1a0681d1061a66e8c6d91
---

# P5-T05: Staged and unstaged changes in the core

Lane C. `peroun-git` reads a repository's status with each path's staged and not-staged marks and
gives the diff of either side, with every rule of the Changes view; the app wraps both as
commands for the file tree and the Changes view.

## Files

- Modify: `crates/peroun-git/src/status.rs` (the stub), `app/src-tauri/src/editor/git.rs` (the
  stubs)
- Tests: `crates/peroun-git/tests/status.rs`, `app/src-tauri/tests/editor_git.rs`; repositories made
  by the tests, plus the hostile repository script of `fixtures/editor/` (read-only)
- Changelog: none (P5-T13 describes the view)

## Behaviour

- `status(dir, git, limits)`: `rev-parse --is-inside-work-tree`; not `true` → `Status { repo:
  false, .. }`. Else `git -c core.fsmonitor=false -c core.quotePath=false status --porcelain=v2
  -z --branch --untracked-files=all --ignored=matching --find-renames` with the Changes view's
  environment (`GIT_OPTIONAL_LOCKS=0` above all, so the index is never refreshed or written) and
  limits, read through the bounded prefix reader.
- Records: `# branch.head <name>` gives `branch` (`(detached)` becomes `detached at <first 7 of
  branch.oid>`, and a repository before its first commit keeps its branch name); `1 XY …` and
  `2 XY … <path> NUL <old path>` give `staged` from X and `unstaged` from Y (`A` added, `M`
  modified, `D` deleted, `R` renamed, `T` type changed, `.` none; `C`, copied, counts as added);
  `u …` gives `conflicted` with both marks `modified`; `? path` gives `untracked`; `! path` gives
  `ignored` (an ignored folder is one entry, its path ending in `/`). Paths are relative to `dir`,
  with `/`; a record whose path leaves `dir` (a repository above `dir`) is kept only for paths
  inside `dir`, made relative to it.
- At most 10,000 entries (`truncated` past that); ignored entries count. Git writes tracked
  changes and conflicts first, then untracked, then ignored records (P5-S1's E9 confirmed it: the
  ordinary and renamed records in path order, then every unmerged record, then untracked, then
  ignored), so a cut only ever drops untracked or ignored entries.
- `file_diff_side(dir, git, path, side, limits)`: `path` must stay inside `dir` and not be ignored,
  through `changes.rs`'s `pub(crate)` `inside` and `ignored_flags`, with `filters_off` for the
  diff's configuration and its untracked-file diff, as `file_diff` uses them (P5-T02 made them
  `pub(crate)` and keeps their signatures). `Staged`: `git diff --cached` (index against `HEAD`, or
  the empty tree before the first commit); `Unstaged`: `git diff` (work tree against the index), and
  an untracked file shows as all added, the way `file_diff` shows one. Both with `--no-color
  --no-ext-diff --no-textconv -U3 -M` and the Changes view's limits (20,000 lines, 2 MiB; past them
  `too_large`), parsed by `parse_patch`; a binary file answers `binary` with no hunks.
- `git_status(cwd)` and `git_file_diff_side(cwd, path, side)`: `check_known(cwd)`, then the
  functions above through the app's `with_git`; answers converted to the spec's types (a
  `FileDiff` as `git_file_diff` gives).

## Interfaces

```rust
// peroun-git::status
pub const MAX_STATUS_ENTRIES: usize = 10_000;
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StatusMark { Added, Modified, Deleted, Renamed, TypeChanged }
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Side { Staged, Unstaged }
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StatusEntry { pub path: String, pub old_path: Option<String>,
    pub staged: Option<StatusMark>, pub unstaged: Option<StatusMark>, pub untracked: bool,
    pub ignored: bool, pub conflicted: bool }
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Status { pub repo: bool, pub branch: Option<String>, pub entries: Vec<StatusEntry>,
    pub truncated: bool }
pub fn status(dir: &Path, git: &Path, limits: Limits) -> Result<Status, GitError>;
pub fn file_diff_side(dir: &Path, git: &Path, path: &str, side: Side, limits: Limits)
    -> Result<FileDiff, GitError>;
// app editor/git.rs
pub fn git_status_with(cwd: &str, known: &[PathBuf], git: &Path) -> Result<StatusList, String>;
pub fn git_file_diff_side_with(cwd: &str, path: &str, side: DiffSide, known: &[PathBuf],
    git: &Path) -> Result<FileDiff, String>;
```

## Tests

Rust, `crates/peroun-git/tests/status.rs`, in repositories the tests make:

- `staged_and_unstaged_marks`: a staged new file → `staged: added`; a modified, unstaged file →
  `unstaged: modified`; a staged deletion → `staged: deleted`.
- `both_sides_of_one_file`: a file modified, staged, then modified again → `staged: modified` and
  `unstaged: modified` in one entry.
- `untracked_and_ignored`: an untracked file → `untracked`; an ignored file → `ignored`; an
  ignored folder of 1,000 files → one entry ending in `/`.
- `renames_have_the_old_path`: a staged `git mv a b` → `path` `b`, `old_path` `a`, `staged:
  renamed`.
- `conflicts_are_marked`: a merge with a conflicting change → `conflicted`.
- `branch_or_detached`: on `main` → `main`; detached → `detached at <7 hex>`; before the first
  commit → the branch name.
- `not_a_repository`: a plain folder → `repo: false`, no entries.
- `status_does_not_write_the_index`: after `status` on a repository with a touched file, the index
  file's size and modified time are unchanged.
- `status_is_bounded`: 10,050 untracked files → 10,000 entries, `truncated`.
- `paths_are_relative_to_the_folder`: `status` of a subfolder lists its own changes relative to
  it, and none from outside it.
- `staged_diff_is_index_against_head`: staged `+b` and unstaged `+c` on one file → the staged diff
  holds `+b` only, the unstaged diff `+c` only.
- `staged_diff_before_the_first_commit`: a staged file in a new repository → all added.
- `untracked_unstaged_diff_is_all_added`.
- `side_diffs_keep_the_limits`: a staged change of 25,000 lines → `too_large`.
- `ignored_files_are_refused`: a side diff of an ignored file fails.
- `repository_programs_never_run`: the hostile repository (`core.fsmonitor`, `diff.external`, a
  textconv driver, a clean filter) → `status` and both side diffs never run the marker.

Rust, `app/src-tauri/tests/editor_git.rs`:

- `status_needs_a_known_folder`: an unknown `cwd` is refused before git runs.
- `paths_must_stay_inside`: a side diff of `../x` or an absolute path is refused.
- `status_dto_shapes`: the JSON of a `StatusList` with each kind of entry matches the spec
  (`typeChanged`, `oldPath`, `null` marks).

## Steps

- [ ] Write the tests above in a sparse worktree; run `cargo nextest run -p peroun-git --test
  status` and `cargo nextest run -p peroun --test editor_git`; they fail. Commit
  `test(P5-T05): …`.
- [ ] `status`, `file_diff_side`, the two commands.
- [ ] The tests pass; `cargo xtask check` passes.
- [ ] `feat(P5-T05): …`.
