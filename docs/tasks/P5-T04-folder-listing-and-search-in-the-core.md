---
id: P5-T04
title: "Folder listing and search in the core"
plan: plan-5-editor
status: done
depends_on: [P5-T02]
test_commit: 7a5bb69378d68d05fd2422b38c0c2f6bef6d01eb
feat_commit: 3daf66152de7d59b52524da034fbae51a0bc6a6c
---

# P5-T04: Folder listing and search in the core

Lane B. The core lists one folder level of a known folder for the file tree, and searches a known
folder's files through `git grep` with the Changes view's safety.

## Files

- Modify: `crates/peroun-git/src/grep.rs` (the stub), `app/src-tauri/src/editor/{tree,search}.rs`
  (the stubs)
- Tests: `crates/peroun-git/tests/grep.rs`, `app/src-tauri/tests/{editor_tree,editor_search}.rs`;
  repositories and folders made by the tests in temporary folders, plus the hostile repository
  script of `fixtures/editor/` (read-only)
- Changelog: none (P5-T11 and P5-T12 describe the views)

## Behaviour

### Folder listing (`editor/tree.rs`)

- `list_folder_with(folder, rel)`: `folder` is a known folder (canonical); `rel` is `""` or a
  relative path with `/` separators. `rel` with an empty, `.` or `..` segment, a NUL, a leading `/`,
  a backslash or an `X:` prefix is refused on every system ("Peroun cannot open this folder here").
  The joined path is canonicalised and must be a folder inside `folder` (a link inside that leads
  out is refused the same way).
- It reads that folder's direct entries once (`read_dir`, no recursion, never following a link to
  decide anything but `inside`), keeping the first 10,000 names the system gives and only counting
  the rest: `kind` `folder` or `file` from the entry's own type, `link` for a symbolic link, whose
  `inside` is true only when its target canonicalises to a path inside `folder` (a regular file or a
  folder), the links of one listing resolved within 2 s in all (on a helper thread; a link not
  resolved by then answers `inside: false`); `inside` is true for every non-link. The `.git` entry
  of any level is left out. Names that are not valid Unicode are left out and counted in
  `unreadable`.
- The kept entries are sorted folders first (folders and links to folders), then the rest, each
  by name compared without regard to case (Unicode lower case), ties by the exact name; `total`
  counts every listed name; `root` is `folder` in its plain form.
- `files_list_with(cwd, rel, known)` checks `cwd` with `check_known`, then answers
  `list_folder_with`; `files_list(cwd, rel)` calls it with `known_folders`.

### Search (`peroun-git::grep`, `editor/search.rs`)

- `grep(dir, git, query, limits)`: refuses a query that is empty, over 1,000 characters or holds a
  NUL or a line break, and an `include` that is absolute, holds `..` or a NUL, or starts with `:`
  (`GitError::Failed("This search is not valid")`). It runs, as an argument list through the
  bounded prefix reader, `git -c core.fsmonitor=false -c core.quotePath=false grep --no-color
  --no-textconv -I -z -n --column --untracked --exclude-standard` plus `-F` (or `-E` for a regular
  expression), `-i` (without match case), `-w` (whole word), `-e <text>`, `--`, and
  `:(glob)<include>` when given, with the Changes view's environment (`GIT_OPTIONAL_LOCKS=0`,
  `GIT_TERMINAL_PROMPT=0`, `GIT_PAGER=cat`, no editor) and its 10 s limit. A folder that is not a
  work tree (`rev-parse --is-inside-work-tree` not `true`) runs the same with `--no-index` in place
  of `--untracked`. Exit status 1 is "no matches".
- Each record is `path NUL line NUL column NUL text`; `column` is git's 1-based byte offset of the
  first match. For a fixed string the core marks every occurrence in the line itself (whole words
  only with "Whole word"; case-insensitive by Unicode simple lower case without "Match case"); for
  a regular expression a second run with `-o` over the files the first one found (at most 500)
  gives each match's text, one record per match, and lines are matched by number. Only the first
  match's `--column` on a line is right with `-o` (P5-S1's E8: git says 4, 9, 17 for matches at 4,
  12 and 17), so the first match takes its column from the record and each later match on the line
  is placed by a forward byte search for its text from the end of the previous one (with "Whole
  word", the first such place with a word bound on both sides); that run passes the names
  with `--literal-pathspecs` after `--`, split by `changes.rs`'s `batches` (P5-T02 made it
  `pub(crate)`) so no command line passes the system's limit.
- Regular expressions are git's extended syntax over bytes (`run.rs` sets `LC_ALL=C`), and `-i`
  folds ASCII letters only; a hit whose byte bounds would split a UTF-8 character is widened to
  whole characters before it becomes UTF-16 units. A trailing `\r` of a record's text (a CRLF
  file) is removed.
  Each match becomes a `GrepHit`: its line, its column and length in UTF-16 units, and the line's
  text cut to 300 characters around the first match on its line (`cut` = the UTF-16 units left out
  before), never splitting a character.
- At most 2,000 hits in 500 files; reaching either stops reading (`capped`). The time limit ends a
  run with what was read and `timed_out`. A pattern git refuses (exit status 128 with "fatal:" on
  standard error) answers `error` with its first line, cut to 200 characters.
- `files_search(cwd, query)`: `check_known`, then `grep` with the git `with_git` finds; the
  paths are relative to `cwd` with `/`. A newer `files_search` stops the running one (one at a
  time for the window): its `git grep` is killed and it answers an empty `SearchResults` (no
  files, 0 matches, no flags, no error). `grep` takes a stop flag for that.

## Interfaces

```rust
// peroun-git::grep
pub const MAX_GREP_MATCHES: usize = 2_000;
pub const MAX_GREP_FILES: usize = 500;
pub const MAX_QUERY_CHARS: usize = 1_000;
pub const HIT_TEXT_CHARS: usize = 300;
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GrepQuery { pub text: String, pub match_case: bool, pub whole_word: bool,
    pub regex: bool, pub include: Option<String> }
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GrepHit { pub line: u32, pub column: u32, pub length: u32, pub text: String, pub cut: u32 }
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GrepFile { pub path: String, pub hits: Vec<GrepHit> }
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct GrepResult { pub files: Vec<GrepFile>, pub matches: usize, pub capped: bool,
    pub timed_out: bool, pub error: Option<String> }
pub fn grep(dir: &Path, git: &Path, query: &GrepQuery, limits: Limits,
    stop: &std::sync::atomic::AtomicBool) -> Result<GrepResult, GitError>;
// setting `stop` kills the run's git and it answers what it has, reading nothing more
// app editor/tree.rs
pub const MAX_FOLDER_ENTRIES: usize = 10_000;
pub const CANNOT_LIST: &str = "Peroun cannot open this folder here";
pub fn list_folder_with(folder: &Path, rel: &str) -> Result<FolderList, String>;
pub fn files_list_with(cwd: &str, rel: &str, known: &[PathBuf]) -> Result<FolderList, String>;
// app editor/search.rs
#[derive(Default)] pub struct SearchRuns { /* the running search's stop flag; managed */ }
pub fn files_search_with(runs: &SearchRuns, cwd: &str, query: &SearchQuery, known: &[PathBuf],
    git: &Path) -> Result<SearchResults, String>;
```

`grep` calls `changes.rs`'s `pub(crate)` helpers `inside` (paths stay in `dir`) and `batches`
(argument lists under the system's limit), whose signatures P5-T02 keeps. `line` is 1-based;
`column` 0-based in UTF-16 units of `text` before cutting, so the editor can place the cursor; `cut`
says how many units of the line's start `text` leaves out.

## Tests

Rust, `crates/peroun-git/tests/grep.rs`, in repositories the tests make:

- `fixed_strings_are_marked_on_every_occurrence`: `alpha beta alpha` → two hits on line 1 with
  columns 0 and 11 and length 5.
- `case_and_whole_word`: `Alpha alphabet` with "alpha": two hits without match case, one (in
  `alphabet`) with it; with whole word and no match case, one (`Alpha`).
- `regular_expressions`: `a[0-9]+` over `a1 a22` → two hits with lengths 2 and 3.
- `regex_columns_after_the_first`: `a+b` as a regular expression over `xx ab yyyy ab z ab` → hits
  at columns 3, 11 and 16 (git's own `-o` columns would give 3, 8 and 16).
- `a_query_starting_with_a_dash_is_text`: "-n" finds the line `x -n y` and is never an option.
- `include_glob`: `src/**/*.ts` finds only files under `src/`; an include of `/etc`, `../x`,
  `:(top)x` or one with a NUL is refused.
- `ignored_and_binary_files_are_not_searched`: a match in a `.gitignore`d file and in a file with a
  NUL byte are absent; one in an untracked, not ignored file is present.
- `outside_a_work_tree`: a folder without a repository, with a `.gitignore`, is searched with its
  ignore rules kept.
- `unicode_columns_are_utf16`: `é😀 alpha` → the hit's column is 4 (two units for the emoji).
- `long_lines_are_cut_around_the_match`: a 10,000-character line → `text` of at most 300
  characters holding the match, `cut` its offset.
- `caps_stop_the_search`: 3,000 matching lines in 10 files → 2,000 hits, `capped`; 600 matching
  files → 500 files, `capped`.
- `odd_file_names_are_literal`: files `[ab].ts`, `a.ts` and `:x.ts` all matching a regular
  expression → each hit belongs to its own file only (the second run read `[ab].ts` literally).
- `regex_hits_never_split_a_character`: `-E 'é.'` over `é😀` → one hit covering `é😀` whole (3
  UTF-16 units), never half the emoji.
- `crlf_lines_lose_their_cr`: a CRLF file's hit text ends without `\r`.
- `stop_ends_a_run`: with a fake `git` (a test script that prints one record and then sleeps 30 s,
  passed as `git`), setting the stop flag answers within 1 s with what it had, and the script's
  process is gone.
- `invalid_patterns_say_so`: `-E` with `a(` → `error` holding git's first line.
- `repository_programs_never_run`: the hostile repository (`core.fsmonitor`, `core.pager`, a
  textconv driver) → the marker never runs.

Rust, `app/src-tauri/tests/editor_tree.rs`:

- `lists_one_level_sorted`: `b.txt`, `A.txt`, `c/` and `D/` → `c`, `D` (folders), then `A.txt`,
  `b.txt`; `total` 4.
- `git_folder_is_hidden`: `.git` absent at the top and in a submodule-like subfolder; `.gitignore`
  present.
- `rel_must_stay_inside`: `..`, `a/../..`, `/etc`, `C:x`, `a\b`, an empty segment and a NUL are
  refused with `CANNOT_LIST` on every system.
- `links_are_marked_not_followed` (Unix): a link to a file inside → `link`, `inside: true`; a link
  to `/tmp` outside → `inside: false`; listing through the outside link is refused.
- `folders_are_bounded`: 10,050 files → 10,000 entries, `total` 10,050; `root` is the folder.
- `odd_names_are_counted` (Linux): a name with invalid UTF-8 bytes → left out, `unreadable` 1.
- `files_list_needs_a_known_folder`: `files_list_with` with an unknown `cwd` is refused.

Rust, `app/src-tauri/tests/editor_search.rs`:

- `search_needs_a_known_folder`: an unknown `cwd` is refused before git runs.
- `a_newer_search_stops_the_older`: with the same sleeping fake `git` for the first call and the
  real one for the second, a second `files_search_with` on the same `SearchRuns` while the first
  runs → the first answers the empty results, the second its own.
- `results_have_relative_paths`: hits in `src/a.ts` show as `src/a.ts`, with the query's flags
  passed through.
- `search_dto_shapes`: the JSON of a `SearchResults` with one file and one hit matches the spec.

## Steps

- [ ] Write the tests above in a sparse worktree; run `cargo nextest run -p peroun-git --test grep`
  and `cargo nextest run -p peroun --test editor_tree --test editor_search`; they fail. Commit
  `test(P5-T04): …`.
- [ ] `grep`, the folder listing and the two commands.
- [ ] The tests pass; `cargo xtask check` passes; `cargo xtask windows-check` builds.
- [ ] `feat(P5-T04): …`.
