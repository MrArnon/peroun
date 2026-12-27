---
id: P4-T27
title: "Reject in the core"
plan: plan-4b-viewers-follow-up
status: todo
depends_on: [P4-T21]
test_commit: null
feat_commit: null
---

# P4-T27: Reject in the core

Lane C. Plan: `docs/plans/plan-4b-viewers-follow-up.md`; spec Section 1 (Accept and reject).
A change's fingerprint, and a reject: the file's text with one change put back as the last commit
has it, saved through the editor's write rule after the hash and the fingerprint are checked again.

## Files

- Modify: `crates/peroun-git/src/hunks.rs`, `app/src-tauri/src/viewer/hunks.rs`
- Tests: new `crates/peroun-git/tests/hunks.rs` (with `fixtures/viewers-4b/hunks/*.json`, P4-S2
  E9), `app/src-tauri/tests/viewer_hunks.rs` (synthetic repositories made by the tests with the
  real git, as Plan 4's `git_full_diff.rs` makes them). The test author deletes
  `app/src-tauri/tests/stubs_4b_c.rs` in the `test(P4-T27)` commit
- Changelog: `changelog.d/viewers-accept-reject.added.md` ("Each change in the code viewer can be
  accepted or rejected, with an undo.")

## Behaviour

- **Fingerprint.** `fingerprint(hunk)`: lower-case hex SHA-256 of the old start as decimal, then
  for each line of the hunk that is removed or added, `\n`, `-` or `+`, and the line's text as
  `DiffLine.text` holds it (context lines are not part of it), exactly P4-S2 E9's rule and its
  fixtures.
- **Reject text.** `revert_text(text, hunk)`: the file's text split into lines keeping each line's
  end (`\n` or `\r\n`); the hunk's new lines (context and added, from `new_start`) must equal the
  text's lines there, else `Moved`; they are replaced by the hunk's old lines (context and
  removed), each removed line taking the line end the file uses (the first line end found, `\n` for
  a file without one). The missing final line end of either side is kept as git reported it. An
  added file (old side empty, status added or untracked) is `NewFile`; a binary diff is `Binary`.
- **The command.** `hunk_revert_with(deps, id, cwd, hunk, base_hash, diff)`:
  1. opens the id's text as the editor does (`editor_open_routed`'s rules: a lossy or read-only file
     answers `refused` with the editor's fixed line);
  2. a text whose hash is not `base_hash` answers `changed`;
  3. `diff(cwd, path)` (the app passes `git_file_diff_full`'s function) gives the hunks; none with
     the fingerprint answers `moved`; a file outside a repository Peroun knows answers `refused`
     "This file is not in a repository Peroun knows";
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
pub fn fingerprint(hunk: &Hunk) -> String;
pub fn revert_text(text: &str, hunk: &Hunk) -> Result<String, RevertError>;
pub fn hunk_revert_with(deps: &ConfigDeps<'_>, id: &str, cwd: &str, hunk: &HunkRef,
    base_hash: &str,
    diff: &dyn Fn(&str, &str) -> Result<peroun_git::FileDiff, String>)
    -> Result<RevertOutcome, String>;
pub struct HunkRef { pub old_start: u32, pub new_start: u32, pub fingerprint: String }
pub enum RevertOutcome { Reverted { base: EditBase, before: String }, Moved, Changed,
    Refused { line: String } }          // JSON `{ kind: "reverted", base, before }` and so on
pub const REVERT_NEW_FILE: &str = "A new file cannot be rejected here";
pub const REVERT_OUTSIDE: &str = "This file is not in a repository Peroun knows";
pub fn editor_save_routed(deps: &ConfigDeps<'_>, id: &str, text: &str, base_hash: &str,
    ends: WriteEnds) -> Result<SaveOutcome, String>;          // Plan 8, unchanged
```

`Hunk`, `DiffLine` and `FileDiff` here are `peroun_git`'s; the app passes
`peroun_git::file_diff_full` with its Plan 4 limits as `diff`.

## Tests

- `fingerprints_match_the_fixtures`: every hunk of `fixtures/viewers-4b/hunks/*.json` gives its
  recorded fingerprint.
- `fingerprints_change_with_the_lines`: one changed character in an added line, a moved old start,
  and a context-only change (fingerprint the same).
- `revert_first_middle_and_last_hunks`: each fixture's expected text after a reject, byte for byte.
- `revert_without_a_final_line_end`: both ways (the commit had it and the file lacks it, and the
  reverse).
- `new_files_are_refused`, `moved_changes_are_refused` (`revert_text` on a text whose lines at
  `new_start` differ).
- `reject_rebuilds_only_that_change` (host): a file with three changes in a test repository; a
  reject of the second leaves the first and third, and git then reports two hunks.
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
