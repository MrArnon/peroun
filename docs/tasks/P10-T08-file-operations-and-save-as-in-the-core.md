---
id: P10-T08
title: "File operations and Save As in the core"
plan: plan-10-release-1-1
status: done
depends_on: [P10-T02]
test_commit: 25916e78f0a5e6c4a126bfa617ecb1f0a3e5b15c
feat_commit: b7f8346b7bcf93036f91ca8ed67d97474fb0623d
---

# P10-T08: File operations and Save As in the core

Lane C. Spec: Goal 7, Research R7, Section 7, Decisions 3, 15 and 35; Plan 5b's P5-T22 rebased on
1.0.0 and cut to the scope (no write back, no split links, no encodings; P10-S1 E1 and E2's
rulings).

## Files

- Modify: `crates/peroun-edit/src/files.rs`, `app/src-tauri/src/editor/{files,save}.rs`
- Tests: new `crates/peroun-edit/tests/files.rs`, `app/src-tauri/tests/{editor_files,
  editor_save_as}.rs`; delete `app/src-tauri/tests/stubs_10_c.rs`
- Create: `docs/adr/<n>-file-operations-and-the-trash.md` (accepted with this task)
- Changelog: `changelog.d/file-operations-core.added.md`

## Behaviour

- **Names** (`check_name`): the spec's rules (Section 7.2), with `windows_rules` true on Windows
  and in the tests that ask for them; `TrailingDot` covers a trailing dot or space; reserved device
  names match in any case, with or without an extension (`con.txt`).
- **`files_create_with`**: `cwd` checked by `check_known`, refused inside `.git`; `rel` checked as
  `files_list` checks it and resolved to a folder inside `cwd`; the name checked; the target refused
  when it has a `.git` component, when `config_route` names it ("Change agent configuration files in
  the configuration view") or when it exists ("A file or folder with that name is already there").
  A file: `peroun_edit::save::create` with no bytes, not private; a folder: `create_folder`.
  Answers `Done { from: None, to }` with the canonical new path.
- **On every operation** (spec, Amendments from the design review, A16, A18, A19): the `.git` and
  config-route checks run on the given path and on the canonical parent joined with the new name,
  case-insensitively, after links; a name with a Unicode format character is refused; a source that
  is a known folder, an open session's folder or an ancestor of either is refused; the act runs on
  the canonical parent joined with the final name.
- **`files_rename_with`** (rename and move): both relative paths checked; the source must exist (a
  link is renamed as the link, never followed); refused when either side has a `.git` component or
  a config route, or the source is the folder itself, a known folder, an open session's folder, or
  a folder holding a nested repository (`.git` at its top, or `count_items(source,
  MAX_COUNTED).nested_git`); the target's parent must exist inside `cwd`. A case-only rename where
  case folds goes through `.peroun-<16 hex>.tmp` in the same folder. `CrossDevice` answers "Peroun
  cannot move this across disks"; `Exists` the line above; `InUse` "beta.ts is in use by another
  program; close it and try again". Answers `Done { from, to }`, both canonical.
- **`files_delete_with`**: the same refusals as a rename's source; a file or folder the UI says
  has unsaved text is the UI's check; then `delete_text` with the name and, for a folder, the
  counted items and cap (a capped count adds "Peroun could not check every item for a nested
  repository"; `None`: "Peroun cannot show this name in a question"), then
  `consent.confirm_delete` (Cancel: `Cancelled`), then `trash.delete` with the canonical parent
  joined with the final name, the final name never resolved. `NoTrash` answers "This system has no
  Trash here; Peroun does not delete files outright";
  `LinkResolved` "Peroun cannot move this link to the Trash here".
- **`rename_no_replace`** per P10-S1 E2: Linux `renameat2(RENAME_NOREPLACE)` and macOS
  `renamex_np(RENAME_EXCL)` through `libc`; where the flag is refused (Linux `EINVAL`, macOS
  `ENOTSUP` or `EINVAL`), a regular file falls back to `rename_by_link` (`linkat` without following,
  then `unlink`) and a link or a folder answers `Unsupported` ("Peroun cannot rename this here
  without risking another file"); Windows
  `MoveFileExW` without `MOVEFILE_REPLACE_EXISTING` (through `windows-sys`). `EXDEV` and
  `ERROR_NOT_SAME_DEVICE` are `CrossDevice`; sharing and lock violations are `InUse`.
- **`SystemTrash`** per P10-S1 E1: the `trash` crate, on macOS with the system library's file
  manager method set explicitly, never scripting the file manager app; a link goes to the Trash
  as the link where E1 found the system does so, else `LinkResolved`.
- **Save As** (`editor_save_as_with`): the core's save dialog opens on the main thread (as
  `viewer_pick` does) at the file's folder with its name; no answer is `Cancelled`. The target must
  lie inside a known folder or be the dialog's answer; no `.git` component; no config route; its
  folder exists; refused when it is in `dirty` ("…is open with unsaved changes"). A missing target
  is created with `create`; an existing one (the system dialog asked; where P10-S1 E8b found a
  dialog backend that does not ask, the core asks natively first) is replaced by Plan 5's
  atomic save with the hash read just before. The text is written as `editor_save` writes it today
  (its line ends; its encoding rules). The new file is granted (`admit` inside a known folder, else
  `admit_picked`), and its id, path and base are answered.

## Interfaces

Copied from P10-T02:

```rust
pub const MAX_NAME_BYTES: usize = 255;
pub const MAX_COUNTED: u32 = 10_000;
pub enum NameError { Empty, Dots, Separator, Control, Git, TooLong, Reserved, BadChar, TrailingDot }
pub enum FileError { Exists, CrossDevice, NotFound, NoTrash, Unsupported, InUse, LinkResolved, Io }
pub fn check_name(name: &str, windows_rules: bool) -> Result<(), NameError>;
pub fn rename_no_replace(from: &Path, to: &Path) -> Result<(), FileError>;
pub fn rename_no_replace_with(from: &Path, to: &Path, call: &dyn Fn(&Path, &Path) -> i32)
    -> Result<(), FileError>;                              // the seam: an errno for the flag call
#[cfg(unix)] pub fn rename_by_link(from: &Path, to: &Path) -> Result<(), FileError>;
pub fn create_folder(path: &Path) -> Result<(), FileError>;
pub struct Counted { pub items: u32, pub capped: bool, pub nested_git: bool }
pub fn count_items(folder: &Path, cap: u32) -> Counted;            // links not followed
pub trait Trash: Send + Sync { fn delete(&self, path: &Path) -> Result<(), FileError>; }
pub struct SystemTrash;
pub enum FileOpOutcome { Done { from: Option<String>, to: String }, Cancelled }
pub enum SavedAs { Saved { id: String, path: String, base: EditBase }, Cancelled }
pub struct FileDeps<'a> { pub known: &'a [PathBuf], pub roots: &'a Roots,
    pub sessions: &'a [PathBuf], pub consent: &'a dyn EditConsent, pub trash: &'a dyn Trash }
pub fn files_create_with(deps: &FileDeps, cwd: &str, rel: &str, name: &str, kind: NewKind)
    -> Result<FileOpOutcome, String>;
pub fn files_rename_with(deps: &FileDeps, cwd: &str, from: &str, to: &str)
    -> Result<FileOpOutcome, String>;
pub fn files_delete_with(deps: &FileDeps, cwd: &str, rel: &str) -> Result<FileOpOutcome, String>;
pub fn editor_save_as_with(state: &ViewerState, id: &str, text: &str, ends: WriteEnds,
    target: Option<&Path>, dirty: &[String], known: &[PathBuf], roots: &Roots)
    -> Result<SavedAs, String>;
pub fn config_route(path: &Path, roots: &Roots, known: &[PathBuf])
    -> Option<Result<ConfigEntry, &'static str>>;                   // Plan 8, called only
```

Tests build `Roots` with Plan 8's test helper over a temporary config folder, a `FakeConsent` and a
`FakeTrash` of their own. The `SystemTrash` tests run only when `PEROUN_SYSTEM_TRASH_TESTS=1` (the
Linux gate's container and the hosted runners; P10-T02's switch), and pass as skipped elsewhere
with a line saying why; they never run on a desk. No test mounts anything.

## Tests

Rust, `crates/peroun-edit/tests/files.rs`: `names_follow_every_rule` (each `NameError`; 255 and 256
bytes), `windows_names_follow_their_rules`, `rename_never_replaces_a_file`,
`rename_never_replaces_a_folder`, `rename_moves_into_another_folder`,
`rename_falls_back_without_the_flag` (Unix: through the seam forcing `EINVAL`; never replaces and
leaves one name), `folders_are_unsupported_without_the_flag`,
`links_never_fall_back_to_a_hard_link`,
`cross_device_moves_are_refused` (only where `PEROUN_LINUX_GATE=1`, between the container's volume
and `/tmp`; skipped elsewhere with a line saying why), `create_folder_never_replaces`,
`count_items_stops_at_the_cap` (9,999, 10,000, 10,001), `count_items_finds_a_nested_git`,
`system_trash_holds_the_file`, `system_trash_takes_a_link_not_its_target` (both switch-gated).

Rust, `app/src-tauri/tests/editor_files.rs`: `create_makes_an_empty_file`, `create_never_replaces`,
`create_needs_a_known_folder`, `paths_must_stay_inside`, `git_components_are_refused`,
`config_paths_are_refused`, `rename_answers_both_canonical_paths`,
`case_only_renames_work_where_case_folds` (macOS and Windows), `the_folder_itself_is_never_moved`,
`known_and_session_folders_are_never_moved_or_deleted` (also an ancestor of either),
`git_through_a_link_is_refused` (`x -> .git`), `format_characters_are_refused_in_names`,
`nested_repositories_are_never_deleted`
(also `vendor/lib/.git` under `vendor/`), `delete_asks_and_cancel_keeps_the_file`,
`delete_counts_a_folder_to_the_cap`, `delete_goes_to_the_trash`, `no_trash_refuses_the_delete`,
`links_are_trashed_as_links`; `#[cfg(windows)]` on the hosted runner:
`windows_reserved_names_are_refused_by_the_host` (`con.txt`), `short_names_reach_no_git_folder`
(`GIT~1`), `a_held_file_says_it_is_in_use`
(switch-gated).

Rust, `app/src-tauri/tests/editor_save_as.rs`: `save_as_creates_the_target_and_grants_it`,
`save_as_replaces_after_the_dialog_asked`, `save_as_refuses_a_dirty_target`,
`save_as_refuses_git_and_config_targets`, `save_as_outside_known_folders_is_picked`,
`cancelled_save_as_writes_nothing`.

## Steps

- [ ] Test author (blind): the tests above; they fail; `test(P10-T08)`.
- [ ] Implementer until green; `cargo xtask check` and `cargo xtask linux`; the hosted runners'
  results for the Trash and Windows tests; `feat(P10-T08)`.
- [ ] Reviewer: spec compliance, the test diff empty, the gate.

## From P10-S1

P10-S1's rulings (spec, Amendments from P10-S1) hold over the passages above.

- **`SystemTrash` (P3).** On macOS a `TrashContext` with `DeleteMethod::NsFileManager`
  (`TrashContextExtMacos`), never the default that scripts the file manager app; on Windows each
  call on a thread of its own (the crate starts COM single-threaded); links go as links, and a
  refusal (`EXDEV` on a Linux volume without a Trash) answers "Peroun cannot move this link to the
  Trash here". On Linux a file or folder on a volume without a Trash is copied to the home Trash and
  removed: trashed.
- **Save As (P10).** Every built dialog backend asks before returning an existing file; no native
  fallback question; a folder is refused.
