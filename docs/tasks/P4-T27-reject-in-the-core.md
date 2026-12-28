---
id: P4-T27
title: "Reject in the core"
plan: plan-4b-viewers-follow-up
status: done
depends_on: [P4-T21]
test_commit: b414dd4fae8d671b3def555742139e1cd3127483
feat_commit: f9060c30cd0847930f08d3d68f0fa7e20754ad70
---

# P4-T27: Reject in the core

Lane C. Plan: `docs/plans/plan-4b-viewers-follow-up.md`; spec Section 1 (Accept and reject).
A change (one run of the whole-file hunk) and its fingerprint, and a reject: the file's text with
one change put back as the last commit has it, saved through the editor's write rule after the
hash and the fingerprint are checked again.

## Files

- Modify: `crates/peroun-git/src/hunks.rs`, `app/src-tauri/src/viewer/hunks.rs`
- Tests: new `crates/peroun-git/tests/hunks.rs` (with `fixtures/viewers-4b/hunks/*.json`, P4-S2
  E9), `app/src-tauri/tests/viewer_hunks.rs` (synthetic repositories made by the tests with the
  real git, as Plan 4's `git_full_diff.rs` makes them). The test author deletes
  `app/src-tauri/tests/stubs_4b_c.rs` in the `test(P4-T27)` commit
- Changelog: `changelog.d/viewers-accept-reject.added.md` ("Each change in the code viewer can be
  accepted or rejected, with an undo.")

## Behaviour

- **Changes.** The whole-file diff is one git hunk, so a change is Plan 4's run, not a hunk.
  `changes(hunk)` walks `hunk.lines` with exactly `runs()`'s rule in
  `app/ui/src/viewer/code/changes/model.ts`: context lines are skipped; a run starts at a non-context
  line and holds the `-` lines from there (none or more), then the `+` lines that follow them. For
  each run: `index` (its first line's index in `hunk.lines`), `removed` and `added` (line counts),
  `old_start` (the old line number of the run's first removed line, or, with none removed, the
  number of old lines before the run, git's convention; P4-S2 E9), `new_start` (the same on the new
  side: the first added line's number, or with none added the new lines before the run) and
  `fingerprint`.
- **Fingerprint.** Lower-case hex SHA-256 of the run's `old_start` as decimal, then for each of
  its removed and added lines, `\n`, `-` or `+`, and the line's text as `DiffLine.text` holds it
  (context lines are not part of it), exactly P4-S2 E9's rule and its fixtures. A reject of one
  run leaves the old starts, and so the fingerprints, of the others unchanged.
- **Reject text.** `revert_text(text, hunk, change)`: the run of `hunk` with `change`'s
  fingerprint, else `Moved`. The file's text split into lines keeping each line's end (`\n` or
  `\r\n`); the run's added lines must equal the text's lines from `new_start` (compared without
  their ends: `DiffLine.text` holds no `\r`, so line ends come from the files), else `Moved`;
  they are replaced by the run's removed lines (inserted after line `new_start`, the new lines
  before it, for a run with no added lines), each removed line taking the line end the file uses
  (the first line end found, `\n` for a file without one). Every other line stays byte for byte.
  A last line that only gains or loses its end shows as removed and added with the same text
  (P4-S2 E9); its reject restores the last commit's end: the restored last line ends as the old
  side did, with or without a line end. An added file (old side empty, status added or
  untracked) is `NewFile`; a binary diff is `Binary`.
- **The command.** `change_revert_with(deps, id, cwd, change, base_hash, diff)`:
  1. opens the id's text as the editor does (`editor_open_routed`'s rules: a lossy or read-only file
     answers `refused` with the editor's fixed line);
  2. a text whose hash is not `base_hash` (the `TextContent.hash` the view read, the editor's
     hash of the same bytes) answers `changed`;
  3. `diff(cwd, path)` (the app passes `git_file_diff_full`'s function) gives the hunks; no run
     of `changes` with the fingerprint answers `moved`; a file outside a repository Peroun knows
     answers `refused` "This file is not in a repository Peroun knows";
  4. `revert_text`; `NewFile` answers `refused` with `REVERT_NEW_FILE`;
  5. `editor_save_routed(deps, id, new_text, base_hash, ends)` with the file's line ends; its
     `Saved` answers `reverted` with the new `base` and `before` (the text before), its `Conflict`
     `changed`, a config route's cancel `refused` "Not saved"; any error `refused` with its line.
- Nothing else writes. The UI's Undo is a plain `editor_save` of `before` with the `base` the
  reject answered, so a file changed since fails as a conflict.

## Interfaces

Copied verbatim from P4-T21:

```rust
pub enum RevertError { Moved, NewFile, Binary }
pub struct Change { pub index: u32, pub old_start: u32, pub new_start: u32, pub removed: u32,
    pub added: u32, pub fingerprint: String }               // one run of a hunk; hex SHA-256
pub struct ChangeRef { pub old_start: u32, pub new_start: u32, pub fingerprint: String }
pub fn changes(hunk: &Hunk) -> Vec<Change>;                 // `runs()`'s rule, P4-S2 E9's
pub fn revert_text(text: &str, hunk: &Hunk, change: &ChangeRef) -> Result<String, RevertError>;
pub fn change_revert_with(deps: &ConfigDeps<'_>, id: &str, cwd: &str, change: &ChangeRef,
    base_hash: &str,
    diff: &dyn Fn(&str, &str) -> Result<peroun_git::FileDiff, String>)
    -> Result<RevertOutcome, String>;
pub enum RevertOutcome { Reverted { base: EditBase, before: String }, Moved, Changed,
    Refused { line: String } }          // JSON `{ kind: "reverted", base, before }` and so on
pub const REVERT_NEW_FILE: &str = "A new file cannot be rejected here";
pub const REVERT_OUTSIDE: &str = "This file is not in a repository Peroun knows";
pub fn editor_save_routed(deps: &ConfigDeps<'_>, id: &str, text: &str, base_hash: &str,
    ends: WriteEnds) -> Result<SaveOutcome, String>;          // Plan 8, unchanged
```

`Hunk`, `DiffLine`, `FileDiff`, `Change` and `ChangeRef` here are `peroun_git`'s (the last two
in `peroun_git::hunks`, deriving `Serialize` and `Deserialize` in camel case, with `serde`, `sha2`
and the dev-dependency `serde_json` that P4-T21 adds to `crates/peroun-git/Cargo.toml`); the app
passes `peroun_git::file_diff_full` with its Plan 4 limits as `diff`. `Hunk` and `DiffLine` have no
serde derive: the fixture tests read the host's JSON shape (P4-S2 E9: `git_file_diff_full`'s
`FileDiff` with `changes`, and `reverts`: `{ fingerprint, after }` per change) through
`serde_json::Value`, mapping `op` `" "`, `"-"` and `"+"` to the `char`.

## Tests

- `changes_match_the_fixtures`: every hunk of `fixtures/viewers-4b/hunks/*.json` gives its
  recorded changes (index, starts, counts, fingerprint), including the file of three changes in
  one whole-file hunk.
- `changes_follow_the_ui_rule`: a `+` run followed by a `-` run with no context between, a `-`
  run alone, a `+` run alone, a run at the first and at the last line; a `+` run alone at the
  top has `old_start` 0 (P4-S2 E9's `added` fixture), and a `-` run alone after three context
  lines has `new_start` 3 (git's starts).
- `fingerprints_change_with_the_lines`: one changed character in an added line, a moved old start,
  and a context-only change (fingerprint the same).
- `revert_first_middle_and_last_changes`: for each fixture change, the expected text after its
  reject, byte for byte; the other changes' lines stay.
- `revert_without_a_final_line_end`: both ways (the commit had it and the file lacks it, and the
  reverse), from the `no-eol` fixture: the change is one removed and one added line with the same
  text, and its reject restores the commit's end.
- `new_files_are_refused`, `moved_changes_are_refused` (`revert_text` on a text whose lines at
  `new_start` differ, and a `ChangeRef` whose fingerprint no run has).
- `reject_rebuilds_only_that_change` (host): a file with three changes in a test repository; a
  reject of the second leaves the first and third, and `changes` of git's new whole-file hunk
  then gives two, with the first and third's fingerprints unchanged.
- `reject_keeps_line_ends_and_encoding`: a CRLF file and a UTF-16 LE file with a BOM keep their line
  ends and encoding. The test repository's `.gitattributes` holds
  `*.txt working-tree-encoding=UTF-16LE-BOM` (set before the file is committed), so git stores and
  diffs the text as UTF-8 and the hunks are text; the editor's save keeps the working file UTF-16.
  A UTF-16 file without that attribute answers `refused` with the binary line (git sees NUL
  bytes), also checked here. P4-S2's E9 records both behaviours.
- `changed_files_are_refused`: a `base_hash` that is not the file's answers `changed` and writes
  nothing.
- `config_files_reject_through_the_config_rule`: a reject in a project's `.claude/settings.json`
  that brings back a hook command asks the fake `Consent` (Plan 8's) once; a cancel writes nothing.
- `read_only_and_lossy_files_refuse`: each answers `refused` with the editor's fixed line.
- `files_outside_a_repository_refuse`: `REVERT_OUTSIDE`.
- `reject_answers_the_text_before`: `before` equals the file's text before the reject; an
  `editor_save` of it with the answered base restores the file byte for byte.

## Steps

- [ ] Test author (blind): the tests above, deleting `app/src-tauri/tests/stubs_4b_c.rs`, in the
  `test(P4-T27)` commit.
- [ ] Implementer: green without editing tests; `cargo xtask check`.
- [ ] Reviewer: spec compliance, the test diff empty, the gate.
