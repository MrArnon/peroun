---
id: P5-T03
title: "Saving files"
plan: plan-5-editor
status: done
depends_on: [P5-T02]
test_commit: 4842ef7e85220dc8738db5a0708cc4c125e85aa3
feat_commit: f47003b4cb807cac04961d326a0831c859c0e6b6
---

# P5-T03: Saving files

Lane A. The core loads an editor's text with the hash it was loaded from, decides whether the file
may be written, writes it atomically in its own encoding and line ends when nobody changed it on
disk since, and compares unsaved text with the file through git. An ADR records the write rule
beside ADR 0013 (viewer file access).

## Files

- Modify: `crates/peroun-edit/src/lib.rs` (the skeleton), `app/src-tauri/src/editor/save.rs` (the
  stubs)
- Create: `crates/peroun-edit/src/{text,save,compare}.rs`; fill `docs/adr/0014-editor-writes.md`
  (P5-T02's placeholder)
- Tests: `crates/peroun-edit/tests/{text,save,compare}.rs`, `app/src-tauri/tests/editor_save.rs`;
  files made by the tests in temporary folders, plus `fixtures/editor/**` (read-only)
- Changelog: `changelog.d/editor-saves.added.md` ("Text files can be edited and saved; a save never
  overwrites changes made on disk since the file was opened.")

## Behaviour

### Text (`peroun-edit::text`)

- `load(path, limit)` opens the file as a regular file without waiting (no FIFO blocks), reads at
  most `limit` + 1 bytes (more is `TooLarge`), and decodes as the viewer does: a UTF-8 BOM, a UTF-16
  LE or BE BOM, else UTF-8; invalid UTF-8 sequences, an unpaired UTF-16 surrogate and an odd
  trailing byte after a UTF-16 BOM are replaced and mark the text `lossy` (the viewer's decoder
  keeps the UTF-16 label for the last two; this one is stricter, since a save would write the
  replacement). Line ends are
  found before they are normalised: only `\r\n` → `Crlf`, only `\n` → `Lf`, none → `None`, any
  other mix (a bare `\n` beside `\r\n`, or a bare `\r`) → `Mixed`. The text handed out has `\n`
  only (`\r\n` and a bare `\r` each become `\n`). The hash is the SHA-256 of the bytes read, as
  64 lower-case hex digits; the stamp is the file's size and modified time in milliseconds.
- `encode(text, encoding, ends)` turns `\n` into the chosen line end and encodes with the
  encoding's BOM (none for UTF-8). Text from `load` with `Lf` or `Crlf` encodes back to the same
  bytes.

### Saving (`peroun-edit::save`)

- `save(path, bytes, base_hash, limit)`: more than `limit` bytes is `TooLarge`. The file is read
  again (as `load` reads it); a different hash answers `Conflict { disk: Some(base) }`, a missing
  file or one now past `limit` `Conflict { disk: None }`, and nothing is written. On Unix a target
  with more than one hard link (`MetadataExt::nlink`) answers `Linked` and nothing is written.
  Otherwise:
  - a temporary file `.peroun-<16 hex>.tmp` (short, so a long target name never passes the
    system's name limit) is created
    in the same folder with `create_new` (so an existing name, or a link planted there, fails and
    a new name is tried, at most 8 times), given the target's permission bits on Unix, written,
    flushed (`sync_all`); the hash is checked once more; the temporary file is renamed over the
    target; on Unix the folder is flushed. On Windows a rename refused because the target is in
    use is tried again 3 times, 100 ms apart, then answers `InUse`.
  - any error after the temporary file exists removes it; the target is unchanged. A target whose
    permissions are read-only (`Permissions::readonly()`: no write bit on Unix, the read-only
    attribute on Windows) answers `ReadOnly` before anything is written, since a rename in a
    writable folder replaces such a file without an error (P5-S1's E5); a target the system then
    refuses to replace for permission also answers `ReadOnly`.
  - success answers `Written` with the new hash and stamp, read back from the written file.
- A target that is not a regular file (a folder, a FIFO, a device) answers `Unreadable`.

### Compare (`peroun-edit::compare`)

- `compare(path, bytes, git, temp_dir, limits)` refuses more than `TEXT_LIMIT` bytes (`TooLarge`),
  writes `bytes` to a new file in `temp_dir` (the app's own temporary folder, never a repository)
  and calls `peroun_git::diff_no_index(git, temp_dir, path, temp file, limits)` (P5-T02: `git diff
  --no-index` with the Changes view's flags and environment, exit status 1 meaning "differs", run
  from `temp_dir` with `GIT_CEILING_DIRECTORIES` set to it) with both paths in their plain form (no
  Windows verbatim prefix); old side the file, new side the text. The temporary file is removed
  whatever happens. A diff past the Changes view's limits answers `too_large`.

### Commands (`app/src-tauri/src/editor/save.rs`)

- **The write rule** (spec, section 2), in `writable(state, id, known)`: `state.granted_as(id)`
  (Plan 4: the path still a regular file inside its root, under its granted name) with the kind
  recorded at open; the kind is `code`, `markdown` or `html`; the origin is not `Server`; the
  file's folder passes `check_known` now, or the origin is `Picked`; no component of the whole
  canonical path is `.git`, picked or not. A refusal answers
  `"This file cannot be saved here"`.
- `editor_open(id)`: `load` with the viewer's text limit (10,485,760 B); `writable` is the rule
  above and not `lossy`; `read_only` is the fixed line when it is not: "Some characters could not
  be read; editing is off so the file is not damaged" (lossy), "This file is outside the folders
  Peroun knows; it opens read-only" (no known folder, not picked), "Files inside .git are not
  edited here", "This file has other names on disk; it is not saved here" (Unix, more than one
  hard link), "This file cannot be saved here" (anything else). A file whose kind changed since
  its id was opened answers Plan 4's `"The file changed; open it again"`.
- `editor_save(id, text, base_hash, line_ends)`: the rule again, then `encode` with the encoding
  `load` finds now (a file whose encoding changed answers `conflict`), then `save`; `Written`
  becomes `SaveOutcome::Saved`, `Conflict` stays one. Errors become the spec's fixed lines: "Too
  large to save here", "The file is read-only", "The file is in use by another program", "This file
  has other names on disk; it is not saved here" (`Linked`), "The file could not be saved".
- `editor_compare(id, text, line_ends)`: the id must be granted (any origin); `compare` with the
  app's temporary folder and the git `with_git` finds; the answer is the Changes view's
  `FileDiff` for the file's relative path.
- Each command runs on a blocking thread, as the viewer's do.

**Cross-platform:** the permission copy, the folder flush and the hard-link path in
`#[cfg(unix)]` (`std` has no stable link count on Windows, and a folder cannot be opened there with
`File::open`); the rename retry in `#[cfg(windows)]`; the read-only check on both; temporary names
ASCII.

### ADR 0014

`docs/adr/0014-editor-writes.md`: the write rule, the hash check and its window, atomic replace,
the hard-link exception, what a save keeps (encoding, line ends, permissions) and drops (extended
attributes, access lists), and why the webview never writes; its status becomes "Accepted".

## Interfaces

```rust
// peroun-edit::text
pub const TEXT_LIMIT: u64 = 10_485_760;
#[derive(Debug, Clone, Copy, PartialEq, Eq)] pub enum Encoding { Utf8, Utf8Bom, Utf16Le, Utf16Be }
#[derive(Debug, Clone, Copy, PartialEq, Eq)] pub enum LineEnds { Lf, Crlf, Mixed, None }
#[derive(Debug, Clone, Copy, PartialEq, Eq)] pub enum WriteEnds { Lf, Crlf }
#[derive(Debug, Clone, PartialEq, Eq)] pub struct Stamp { pub hash: String, pub bytes: u64, pub modified_ms: u64 }
#[derive(Debug, Clone, PartialEq, Eq)] pub struct Loaded { pub text: String, pub encoding: Encoding,
    pub lossy: bool, pub line_ends: LineEnds, pub stamp: Stamp }
#[derive(Debug, Clone, PartialEq, Eq)] pub enum EditError { Unreadable, TooLarge, ReadOnly, InUse, Linked, Failed }
pub fn load(path: &Path, limit: u64) -> Result<Loaded, EditError>;
pub fn encode(text: &str, encoding: Encoding, ends: WriteEnds) -> Vec<u8>;
pub fn hash_hex(bytes: &[u8]) -> String;
// peroun-edit::save
#[derive(Debug, Clone, PartialEq, Eq)] pub enum Saved { Written(Stamp), Conflict { disk: Option<Stamp> } }
pub fn save(path: &Path, bytes: &[u8], base_hash: &str, limit: u64) -> Result<Saved, EditError>;
// peroun-edit::compare
pub fn compare(path: &Path, bytes: &[u8], git: &Path, temp_dir: &Path, limits: peroun_git::Limits)
    -> Result<peroun_git::FileDiff, EditError>;
// app editor/save.rs, testable without the framework
pub fn editor_open_with(state: &ViewerState, id: &str, known: &[PathBuf]) -> Result<EditorText, String>;
pub fn editor_save_with(state: &ViewerState, id: &str, text: &str, base_hash: &str,
    ends: editor::WriteEnds, known: &[PathBuf]) -> Result<SaveOutcome, String>;
pub fn editor_compare_with(state: &ViewerState, id: &str, text: &str, ends: editor::WriteEnds,
    git: &Path, temp_dir: &Path) -> Result<FileDiff, String>;
pub const CANNOT_SAVE: &str = "This file cannot be saved here";
```

Tests set up ids through Plan 4's `ViewerState::admit`, `admit_picked`, `admit_relative`,
`record_kind` and P5-T02's `grant_read`, with `ResolvedPaths` for links.

Tests that rely on a refused permission (a read-only folder, a 0o444 file) skip when they run
as root, as the Linux container may.

## Tests

Rust, `crates/peroun-edit/tests/text.rs`:

- `utf16_damage_is_lossy`: a UTF-16 LE text with an unpaired surrogate, and one with an odd
  trailing byte, load as `lossy`.
- `decodes_as_the_viewer_does`: the fixtures' UTF-8, UTF-8 with BOM, UTF-16 LE and BE texts give
  their encodings and texts; the invalid-UTF-8 fixture gives `lossy` with U+FFFD.
- `line_ends_are_found`: LF only → `Lf`, CRLF only → `Crlf`, CRLF with one bare LF → `Mixed`, a
  bare CR → `Mixed`, one line without an end → `None`; the text has `\n` only.
- `encode_round_trips_byte_for_byte`: for each encoding × `Lf`/`Crlf` × with and without a final
  line end, `encode(load(f).text, …)` equals the file's bytes.
- `hash_is_sha256_hex`: `hash_hex(b"abc")` is the known 64-digit digest; `load`'s hash equals
  `hash_hex` of the file's bytes.
- `too_large_and_special_files`: a file of `limit` + 1 bytes → `TooLarge`; a folder → `Unreadable`;
  (Unix) a FIFO → `Unreadable` within 10 s.

Rust, `crates/peroun-edit/tests/save.rs`, in temporary folders:

- `saves_replace_the_file_atomically`: `save` with the loaded hash writes the new bytes, answers
  `Written` with their hash and size, and leaves no `.*.peroun-*.tmp` file; (Unix) the file's
  inode changed.
- `a_changed_file_is_a_conflict`: after another write, `save` with the old hash answers
  `Conflict { disk: Some(stamp) }` with the new content's hash, and the file keeps that content.
- `a_gone_file_is_a_conflict_without_a_base`: the file removed → `Conflict { disk: None }`, and no
  file is created.
- `keep_mine_saves_with_the_disk_hash`: `save` with the hash from that conflict writes.
- `permissions_are_kept` (Unix): a file with mode 0o750 keeps 0o750.
- `symlinks_keep_pointing_at_the_file` (Unix): saving through the canonical path of a link's
  target leaves the link a link that reads the new bytes.
- `hard_linked_files_are_refused` (Unix): with a second hard link, `save` answers `Linked` and both
  names keep the old bytes.
- `long_names_save`: a target whose name is 250 bytes long saves (the temporary name is short).
- `a_file_grown_past_the_limit_is_a_conflict`: a file rewritten to `limit` + 1 bytes after the
  load → `Conflict { disk: None }`, nothing written.
- `a_failed_write_leaves_the_old_file` (Unix): with the folder made read-only, `save` answers an
  error, the old bytes stay and no temporary file remains.
- `read_only_files_are_refused`: (Unix) a 0o444 file in a writable folder and one in a read-only
  folder, (Windows) a file with the read-only attribute → `ReadOnly`, bytes unchanged.
- `too_large_bytes_are_refused`: `limit` + 1 bytes → `TooLarge`, nothing written.

Rust, `crates/peroun-edit/tests/compare.rs`:

- `compare_shows_disk_against_the_text`: a file `a\nb\n` and text `a\nc\n` → one hunk with `-b`
  and `+c`, old numbers from the file; equal bytes → no hunks.
- `compare_runs_no_repository_configuration`: the file inside the fixture's hostile repository
  (`diff.external`, a textconv driver and `core.fsmonitor` pointing at a marker script) → the
  marker never runs, and the temporary file is gone after.

Rust, `app/src-tauri/tests/editor_save.rs`, with `editor_*_with` and Plan 4's `ViewerState`:

- `known_folder_files_are_writable`: an id for a file inside a known folder opens with
  `writable: true`, `readOnly: null`, its encoding, line ends and base; a save answers `saved`.
- `picked_files_are_writable`: an `admit_picked` file outside every known folder saves.
- `link_files_outside_known_folders_are_read_only`: a chat-link file outside every known folder
  opens read-only with the outside line, and a save answers `CANNOT_SAVE`.
- `server_grants_are_read_only`: a `grant_read` file opens read-only; a save is refused.
- `picked_files_under_git_are_refused`: `admit_picked` on `.git/hooks/pre-commit` of a repository
  outside every known folder opens read-only with the `.git` line, and a save is refused.
- `git_folders_are_never_written`: `.git/config` and `.git/hooks/pre-commit` inside a known
  repository open read-only with the `.git` line; a save is refused and the bytes stay.
- `lossy_and_non_text_files_are_read_only`: the invalid-UTF-8 fixture opens read-only with the
  lossy line; an id recorded as `table` answers `CANNOT_SAVE` on save.
- `save_checks_the_rule_again`: with the known folder no longer known, a save is refused.
- `kind_change_is_refused`: an id opened as code whose file now starts with the PNG signature
  answers "The file changed; open it again" for open and save.
- `line_ends_and_encoding_round_trip`: a UTF-16 LE CRLF file edited and saved with `crlf` reads
  back as UTF-16 LE with its BOM and CRLF.
- `compare_answers_a_file_diff`: `editor_compare_with` gives the hunks of the crate test, with
  the file's relative path.
- `save_outcome_shapes`: the JSON of both outcomes matches the spec.

## Steps

- [ ] Write the tests above in a sparse worktree; run `cargo nextest run -p peroun-edit` and
  `cargo nextest run -p peroun --test editor_save`; they fail. Commit `test(P5-T03): …`.
- [ ] `text`, `save` and `compare`; the commands; ADR 0014.
- [ ] The tests pass; `cargo xtask check` passes; `cargo xtask windows-check` builds the Windows
  paths.
- [ ] `feat(P5-T03): …`.
