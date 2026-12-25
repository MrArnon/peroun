---
id: P3-T26
title: "Working-tree changes"
plan: plan-3c-composer-and-sessions
status: done
depends_on: [P3-T25]
test_commit: c0a21e8062e95334c04844a3317d874af5f95637
feat_commit: 37ec3782d6a4ffad31a972a9558dd0a98c707ab0
---

# P3-T26: Working-tree changes

Lane C, second. The core lists what changed in a folder against the last commit and gives one
file's diff as hunks, through the safe git runner, never reading a file git ignores.

## Files

- Create: `crates/peroun-git/src/changes.rs`
- Modify: `crates/peroun-git/src/lib.rs`, `app/src-tauri/src/changes.rs` (the stub)
- Tests: `crates/peroun-git/tests/changes.rs`, `app/src-tauri/tests/git_changes.rs`; fixture
  `crates/peroun-git/tests/fixtures/two-hunks.patch` (synthetic)
- Changelog: none (P3-T34 describes the feature)

## Behaviour

- **Repository and base.** Outside a work tree → `ChangeList { repo: false, files: [], ignored:
  [], truncated: false }`. The base is `HEAD`, or the empty tree when the repository has no commit
  (`hash-object -t tree --stdin` with empty input).
- **Paths.** Answers use paths relative to `dir` with `/`; changes outside `dir` are left out. A
  requested path must be relative, contain no `..` once normalised, and resolve (through any
  existing symlinks) inside `dir`; else `GitError::InvalidPath`. Paths reach git as
  `:(literal)<path>` pathspecs, so no glob runs.
- **Ignored.** Requested paths that `check-ignore` names are returned in `ignored`, and never
  passed to status, diff or a file read. `check-ignore` exiting 1 means none.
- **List** (`changes`): `status --porcelain=v2 -z --untracked-files=all` for the status of each
  entry (`1`, `2` with the rename's old path, `?` untracked; `u` unmerged as modified) and
  `diff --numstat -z -M --no-ext-diff --no-textconv <base>` for the counts; binary when numstat
  gives `-`. Untracked files: additions are their line count when the file is at most 2 MiB and has
  no NUL in its first 8,000 bytes, else `binary` or no counts. At most 2,000 files (`truncated`).
  Sorted by path.
- **Diff** (`file_diff`): an ignored path → `GitError::Ignored`. Tracked: `diff --no-color
  --no-ext-diff --no-textconv -U3 -M <base> -- :(literal)<path>` parsed into hunks; a `Binary files`
  line → `binary`. Untracked: the file read whole (at most 2 MiB) as one hunk of added lines, or
  `binary`. A patch over 2 MiB or 20,000 lines → `too_large` with no hunks.
- **Lines.** `op` is `' '`, `'-'` or `'+'`; `old_no` and `new_no` count from the hunk header;
  a trailing `\r` is dropped; `\ No newline at end of file` lines are dropped; text is otherwise
  kept as it is (the UI shows control characters visibly).
- The host: `git_changes(cwd, paths)` and `git_file_diff(cwd, path)` run `check_known` first,
  then these, and map to the DTOs of P3-T19 (`op` serialised as `" "`, `"-"`, `"+"`; statuses as
  lowercase words, `typeChanged` camelCase). Errors become fixed messages: `InvalidPath` "This path
  is outside the folder", `Ignored` "This file is ignored by git", `TimedOut` "Git took too long",
  `TooLarge` "Too large to show", `NotFound` "Git was not found", `Failed(line)` "Git failed: <line>".

## Interfaces

```rust
// crates/peroun-git/src/changes.rs
pub const MAX_CHANGED_FILES: usize = 2_000;
pub const MAX_DIFF_BYTES: usize = 2 * 1024 * 1024;
pub const MAX_DIFF_LINES: usize = 20_000;
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChangeStatus { Added, Modified, Deleted, Renamed, Untracked, TypeChanged }
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChangedFile { pub path: String, pub old_path: Option<String>, pub status: ChangeStatus,
    pub additions: Option<u32>, pub deletions: Option<u32>, pub binary: bool }
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ChangeList { pub repo: bool, pub files: Vec<ChangedFile>, pub ignored: Vec<String>,
    pub truncated: bool }
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DiffLine { pub op: char, pub text: String, pub old_no: Option<u32>,
    pub new_no: Option<u32> }
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Hunk { pub old_start: u32, pub old_lines: u32, pub new_start: u32, pub new_lines: u32,
    pub header: String, pub lines: Vec<DiffLine> }
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FileDiff { pub path: String, pub status: ChangeStatus, pub binary: bool,
    pub too_large: bool, pub hunks: Vec<Hunk> }
pub fn changes(dir: &Path, git: &Path, paths: Option<&[String]>, limits: Limits)
    -> Result<ChangeList, GitError>;
pub fn file_diff(dir: &Path, git: &Path, path: &str, limits: Limits) -> Result<FileDiff, GitError>;
pub fn parse_patch(patch: &str) -> Vec<Hunk>;
// run.rs: GitError gains InvalidPath and Ignored
```

## Tests

Rust, `crates/peroun-git/tests/changes.rs`, on temporary repositories (skipped with a message when
no git is found):

- `statuses_and_counts`: committed `a.txt`, `b.txt`, `c.txt`; then `a.txt` gains 2 lines and loses
  1, `e.txt` is staged new, `b.txt` deleted, `c.txt` moved to `c2.txt` with `git mv`, `f.txt`
  untracked with 3 lines → `a.txt` modified +2 −1, `b.txt` deleted, `c2.txt` renamed from `c.txt`,
  `e.txt` added, `f.txt` untracked +3; sorted by path.
- `paths_filter_and_ignored`: paths `a.txt`, `.env` (ignored), `f.txt` → files for `a.txt` and
  `f.txt`; `ignored: [".env"]`; `.env` never read (its permissions set to unreadable on Unix and
  the call still succeeds).
- `paths_must_stay_inside`: `../x`, `/etc/hosts` (or `C:\Windows\win.ini`), `a/../../x`, and (Unix)
  a symlink to a folder outside → `InvalidPath`.
- `glob_characters_are_literal`: a file named `[ab].txt` changed, a path `*.txt` requested →
  nothing but an exact match.
- `repository_without_commits`: a staged `n.txt` → added; its diff is all `+`.
- `not_a_repository`: `repo: false` and no files.
- `relative_to_a_subfolder`: listing `src/` leaves out changes in the root and names `src/x.ts` as
  `x.ts`.
- `diff_hunks`: a modified file → hunks with headers and line numbers as `git diff` printed them;
  a CRLF file's lines have no `\r`.
- `untracked_and_binary`: an untracked text file → one hunk of `+` lines numbered from 1; a PNG →
  `binary` with no hunks.
- `large_diffs_are_marked`: 25,000 changed lines → `too_large`, no hunks.
- `repository_programs_never_run` (Unix): config `diff.external`, a `diff.evil.textconv` driver
  bound by `.gitattributes` and `core.fsmonitor`, each a script that creates a marker → `changes`
  and `file_diff` succeed and no marker exists.
- `parse_patch_fixture`: `two-hunks.patch` → two hunks with the expected starts, counts, ops and
  numbers; the no-newline marker dropped.

Rust, `app/src-tauri/tests/git_changes.rs`:

- `unknown_folders_are_refused`: a folder outside the known ones → "Not a folder Peroun knows".
- `dto_shapes`: a `ChangeList` and a `FileDiff` serialise to the camelCase JSON of P3-T19
  (`oldPath`, `tooLarge`, `"op": "+"`, `"status": "typeChanged"`).
- `errors_are_fixed_phrases`: each `GitError` maps to its message, and `Failed` keeps only its
  cleaned first line.

## Steps

- [ ] Write the tests and the fixture above in a sparse worktree without implementation sources.
- [ ] Run `cargo nextest run -p peroun-git --test changes` and `cargo nextest run -p peroun
  --test git_changes`; they fail. Commit `test(P3-T26): …`.
- [ ] `changes.rs` with its parsers; the two commands and their DTO mapping.
- [ ] The tests pass; `cargo xtask check`; `cargo xtask windows-check` compiles.
- [ ] `feat(P3-T26): …`.
