---
id: P3-T25
title: "Git-aware file list"
plan: plan-3c-composer-and-sessions
status: done
depends_on: [P3-T19]
test_commit: b51e6e83f04fdc68911b767d13895ebb082760ec
feat_commit: 42a40042cc8e171167ef9641ada160812be2f197
---

# P3-T25: Git-aware file list

Lane C, first. The core lists a session folder's files and folders for the mention picker: what
git tracks or would track, or a bounded walk outside git; it ranks them for a query. It also adds
the safe git runner and the known-folder check that P3-T26 and P3-T27 reuse.

## Files

- Create: `crates/peroun-git/src/{run.rs,files.rs}`
- Modify: `crates/peroun-git/src/lib.rs`, `app/src-tauri/src/known_folder.rs` and
  `app/src-tauri/src/files.rs` (the stubs)
- Tests: `crates/peroun-git/tests/files.rs`, `app/src-tauri/tests/workspace_files.rs`
- Changelog: none (P3-T29 describes the feature)

## Behaviour

### Safe git runner (`run.rs`)

- Runs `git` as an argument list: `-c core.fsmonitor=false -c core.quotepath=off -C <dir>
  <args…>`, stdin closed, with `GIT_OPTIONAL_LOCKS=0`, `GIT_TERMINAL_PROMPT=0` and `LC_ALL=C` added
  to the environment. It kills the child when the time limit passes (`TimedOut`) and stops reading
  once the output limit is reached (`TooLarge`). A non-zero exit gives `Failed` with the first line
  of stderr cleaned of control characters and cut at 200 bytes.
- Defaults: 10 s and 32 MiB.

### File list (`files.rs`)

- `list_files(dir, git)`: when `dir` is inside a work tree (`rev-parse --is-inside-work-tree`
  prints `true`), `ls-files -z --cached --others --exclude-standard`, run in `dir`, so paths are
  relative to it; duplicates removed; every parent folder of a listed file added as a folder entry
  (`src` for `src/a.ts`). At most 50,000 files (`truncated` past that). `repo: true`.
- Outside a work tree, a walk of `dir`: entries whose name starts with `.` and folders named
  `node_modules` are skipped; symlinks are listed but never followed; at most 12 levels below
  `dir` and 20,000 entries (`truncated`). `repo: false`.
- Paths use `/`, never start with `./`, and keep their Unicode. CRLF in git output is tolerated.
- **Ranking** (`rank`): the query is trimmed and lowercased; a leading `@` is dropped.
  - Empty query: folders first, then files, by depth, then by path.
  - Otherwise an entry matches when the query's characters appear in its lowercased path in
    order. Tiers, best first: the base name starts with the query; the base name contains it; the
    path contains it; the characters only appear in order. A query holding `/` uses only the
    path tiers. Within a tier, shorter paths first, then by path.
  - `limit` is clamped to 1–200.

### Host (`known_folder.rs`, `files.rs`)

- `check_known(cwd, known)`: the canonical, existing folder behind `cwd` must equal one of the
  canonical `known` folders or lie inside one; else "Not a folder Peroun knows". `..` and symlinks
  are resolved before the check.
- `known_folders(app)`: the known repositories (`AppState`) plus the folder of every open agent
  session.
- `workspace_files(cwd, query, limit)`: `check_known`, then the list from `FileListCache` (one
  list per canonical folder, kept 15 s, at most 8 folders, the least recently used dropped), then
  `rank` → `FileMatches { files, truncated, repo }`.

## Interfaces

```rust
// crates/peroun-git/src/run.rs
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Limits { pub timeout: std::time::Duration, pub max_output: usize }
pub const DEFAULT_LIMITS: Limits; // 10 s, 32 MiB
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum GitError { NotFound, TimedOut, TooLarge, Failed(String) }
pub fn run_git(git: &std::path::Path, dir: &std::path::Path, args: &[&str], limits: Limits)
    -> Result<Vec<u8>, GitError>;

// crates/peroun-git/src/files.rs
pub const MAX_LISTED_FILES: usize = 50_000;
pub const WALK_MAX_ENTRIES: usize = 20_000;
pub const WALK_MAX_DEPTH: usize = 12;
#[derive(Debug, Clone, Copy, PartialEq, Eq)] pub enum EntryKind { File, Folder }
#[derive(Debug, Clone, PartialEq, Eq)] pub struct Entry { pub path: String, pub kind: EntryKind }
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct FileList { pub entries: Vec<Entry>, pub truncated: bool, pub repo: bool }
pub fn list_files(dir: &std::path::Path, git: &std::path::Path, limits: Limits)
    -> Result<FileList, GitError>;
pub fn rank(list: &FileList, query: &str, limit: usize) -> Vec<Entry>;

// app/src-tauri/src/known_folder.rs
pub fn check_known(cwd: &str, known: &[std::path::PathBuf]) -> Result<std::path::PathBuf, String>;
pub fn known_folders(app: &tauri::AppHandle) -> Vec<std::path::PathBuf>;

// app/src-tauri/src/files.rs
pub const CACHE_TTL: std::time::Duration = std::time::Duration::from_secs(15);
pub const CACHE_FOLDERS: usize = 8;
impl FileListCache {
    pub fn get_or_load(&self, folder: &std::path::Path, now: std::time::Instant,
        load: impl FnOnce() -> Result<FileList, GitError>) -> Result<FileList, GitError>;
}
```

## Tests

Rust, `crates/peroun-git/tests/files.rs`, on temporary repositories made with the git found by
`git_program` (a test is skipped with a message when there is none):

- `lists_tracked_and_untracked_not_ignored`: `a.txt` committed, `b.txt` untracked, `src/c.ts`
  staged, `.env` and `node_modules/x.js` ignored by `.gitignore` → `a.txt`, `b.txt`, `src/c.ts`,
  `.gitignore`, folder `src`; no `.env`, no `node_modules`; `repo: true`.
- `lists_relative_to_a_subfolder`: listing `src/` gives `c.ts`, not `src/c.ts`.
- `unicode_paths_stay_whole`: `ünï code.txt` is listed as itself.
- `hooks_and_fsmonitor_never_run` (Unix): the repository's config sets `core.fsmonitor` to a
  script that creates a marker file → the list succeeds and no marker exists.
- `walks_a_plain_folder`: a folder (not a repository) with `.secret/key.txt`, `node_modules/y.js`
  and `a/b/c.txt` → folders `a`, `a/b`, file `a/b/c.txt`, nothing else; `repo: false`.
- `walk_limits`: 14 nested folders → no entry deeper than 12 levels; 20,050 files → 20,000
  entries and `truncated`.
- `symlinks_are_not_followed` (Unix): a link to `/` inside the folder is listed once and not
  entered.
- `slow_or_noisy_git_is_stopped`: a fake `git` program (a script that sleeps 5 s) with a 200 ms
  limit → `TimedOut` within 2 s; one that prints 10 MiB with a 1 MiB limit → `TooLarge`.
- `rank_tiers`: entries `src/alpha.ts`, `alpha` (folder), `alpha/readme.md`, `docs/xalpha.md`,
  `a/l/p/h/a.txt`, `beta.md`; query `alpha` → `alpha`, `src/alpha.ts`, `docs/xalpha.md`,
  `alpha/readme.md`, `a/l/p/h/a.txt`; `beta.md` absent.
- `rank_with_a_slash_and_an_at`: `@src/al` matches `src/alpha.ts` only.
- `rank_empty_query`: folders first, by depth, then files by depth and path.
- `rank_limit_is_clamped`: limit 0 gives 1 entry, 1,000 gives at most 200.

Rust, `app/src-tauri/tests/workspace_files.rs`:

- `unknown_folders_are_refused`: known `[repo]` → `repo` and `repo/src` pass; another temporary
  folder, `repo/../other` and (Unix) a symlink inside `repo` that points out → "Not a folder
  Peroun knows".
- `cache_reuses_within_its_ttl`: two loads of one folder 10 s apart → one load call; 16 s apart →
  two; a ninth folder drops the least recently used one.
- `load_errors_are_not_cached`: a failing load, then a good one → the good list.

## Steps

- [ ] Write the tests above in a sparse worktree without implementation sources.
- [ ] Run `cargo nextest run -p peroun-git --test files` and `cargo nextest run -p peroun --test
  workspace_files`; they fail. Commit `test(P3-T25): …`.
- [ ] `run.rs`, `files.rs` and their exports; the known-folder check; the cache and the command.
- [ ] The tests pass; `cargo xtask check`; `cargo xtask windows-check` compiles.
- [ ] `feat(P3-T25): …`.
