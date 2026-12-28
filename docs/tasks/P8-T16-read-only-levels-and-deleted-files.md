---
id: P8-T16
title: "Read-only levels and deleted files"
plan: plan-8b-agent-configuration-follow-up
status: done
depends_on: [P8-T15]
test_commit: cac78b156873d638d1dc63476656345af7f560ee
feat_commit: d61fa5d045828384ebc1ecd0a7c39eb4f80a9018
---

# P8-T16: Read-only levels and deleted files

Lane A, after P8-T15. Plan: `docs/plans/plan-8b-agent-configuration-follow-up.md`; spec Sections 8
and 11. Every write path refuses a level the view shows read-only; deleted config files with
backups are listed and restored through the write rule.

## Files

- Modify: `app/src-tauri/src/config/{rulings,deleted}.rs`
- Tests: new `app/src-tauri/tests/{config_rulings,config_deleted}.rs`
- Changelog: `changelog.d/config-read-only-levels.fixed.md` ("A level the configuration view shows
  read-only can no longer be written from a form, a hook switch or the editor."),
  `changelog.d/config-deleted-files.added.md` ("Deleted configuration files can be restored from
  their backups after a restart.")

## Behaviour

- **Rulings.** `Rulings` keeps, behind a mutex, a map from `(canonical settings file, level)` to
  its line (`TEXT_OTHER_CONFIG_DIR` at `User`, `TEXT_SAME_FILE` at `Project`), each project entry
  with the folder that recorded it, and the set of folders (`None` for "Everywhere") recorded so
  far. `record(rulings, folder, ruled)` replaces every `User` entry, whatever the folder (the user
  tier does not depend on it), and the `Project` entries recorded for that folder, with `ruled`,
  and marks the folder recorded; an empty `ruled` clears them. An overview whose provenance
  failed has no tiers and so no `User` entry, and clears a user ruling, as Plan 8's fallback then
  shows that level writable (Decision 50). `ensure_with` does nothing once any
  folder is recorded; else it calls `provenance(scratch)` once and records `(<config>/settings.json,
  User, TEXT_OTHER_CONFIG_DIR)` when the answer's `user` tier names a file outside the canonical
  config directory (the overview's own test), and records nothing on an `Err`. A second
  `ensure_with` after an `Err` asks again (nothing was recorded), but never more than once per
  write command.
- **Refusal.** `refusal(rulings, path, level)` takes the canonical target path and the target's
  level (its `ConfigTarget`'s or `ConfigEntry`'s) and answers:
  - for a `TEXT_OTHER_CONFIG_DIR` entry, the line for a `User` target, and for a target of any
    level that lies under the canonical config directory (the user level's other files:
    `CLAUDE.md`, agents, commands, skills, output styles, rules and `keybindings.json`, and project
    memory under `projects/`);
  - for a `TEXT_SAME_FILE` entry, the line for a `Project` target that is the recorded file, one
    of the recording folder's own files (`<project>/CLAUDE.md` too) or a path in its `.claude`
    folder, tested as given and canonical, so a `.claude` folder that links to the config folder
    is refused too, as Plan 8's `level_read_only` marks every `Project` item read-only; projects
    below the recording folder keep their own files writable, and a `Local` target and a `User`
    target of the same file stay writable, as Plan 8's view shows them (Decision 49, spec
    amendment 1 of the final review);
  - else `None`. Every write path
  P8-T14 wired answers it: a preview as a `Problem` with path `""` (Save disabled), a save, a new
  file, a delete, a restore, a key move and an editor save as an `Err` with the line, and the
  editor's open as the read-only line, through the `refused` closure P8-T14's `editor_open`
  passes to `editor_open_routed`. The write commands, `config_open`, `editor_open` and
  `editor_save` call P8-T14's `ensure_rulings` before anything else (the editor's two only for a
  config path); lane A writes no wiring.
- **Deleted files.** `deleted_with(deps)` reads each folder of the backups directory (its `path`
  record, at most `MAX_PATH_CHARS`), keeps a record whose path does not exist and whose
  `config_route` under today's roots and known folders is `Some(Ok(entry))` with no ruling, and
  answers at most `MAX_DELETED_LISTED`, newest backup first: an id from `ConfigIds::issue(entry)`,
  the entry's level and kind, Plan 8's label for it, the path for display and `Backups::list`.
  Unreadable folders and records are skipped.
- **Restore.** `restore_deleted_with(deps, deleted_id, backup_id)` reads the backup's bytes
  (`Backups::read`), and answers a preview of a new file with those bytes: `base_hash` absent (a
  file there at the save is a conflict), the old text empty for the code-key and guard comparison
  (so every code key in it asks), `bypass_set` against no old value, and Plan 8's checks for its
  kind. Saving it creates the file through `peroun_edit::save::create` and the write rule's folder
  creation, as `config_new`'s save does, and backs nothing up (there is no file).

## Interfaces

Copied verbatim from P8-T14 and Plan 8's P8-T02:

```rust
#[derive(Default)]
pub struct Rulings { /* (canonical settings file, level) → line, for the app run */ }
pub fn record(rulings: &Rulings, folder: Option<&Path>,
    ruled: &[(PathBuf, Level, &'static str)]);
pub fn ensure_with(rulings: &Rulings, roots: &Roots, scratch: &Path,
    provenance: &dyn Fn(&Path) -> Result<ConfigProvenance, String>);
pub fn refusal(rulings: &Rulings, path: &Path, level: Level) -> Option<&'static str>;
pub fn deleted_with(deps: &ConfigDeps<'_>) -> Result<Vec<DeletedFile>, String>;
pub fn restore_deleted_with(deps: &ConfigDeps<'_>, deleted_id: &str, backup_id: &str)
    -> Result<Preview, String>;
pub fn preview_with(deps: &ConfigDeps<'_>, target: &ConfigTarget, edits: &[SettingsEdit],
    base_hash: Option<&str>) -> Result<Preview, String>;                  // Plan 8
pub fn save_with(deps: &ConfigDeps<'_>, preview_id: &str) -> Result<ConfigSaved, String>;
pub fn hook_set_on_with(deps: &ConfigDeps<'_>, hook_id: &str, on: bool) -> Result<Preview, String>;
pub fn editor_save_routed(deps: &ConfigDeps, id: &str, text: &str, base_hash: &str,
    ends: WriteEnds) -> Result<SaveOutcome, String>;
pub fn editor_open_routed(viewer: &ViewerState, id: &str, known: &[PathBuf], roots: &Roots,
    refused: &dyn Fn(&Path) -> Option<String>) -> Result<EditorText, String>;   // P8-T14
pub fn overview_with(deps: &OverviewDeps, folder: Option<&str>) -> Result<ConfigOverview, String>;
impl Backups { pub fn new(dir: PathBuf) -> Backups; pub fn before(&self, path: &Path, now_ms: u64)
    -> io::Result<()>; pub fn list(&self, path: &Path) -> Vec<Backup>;
    pub fn read(&self, path: &Path, id: &str) -> io::Result<Vec<u8>>; }
pub struct DeletedFile { pub id: String, pub level: Level, pub kind: ItemKind, pub label: String,
    pub path: String, pub backups: Vec<Backup> }                          // config/types.rs
```

```rust
pub struct OverviewDeps<'a> { pub env: &'a Env, pub known: &'a [PathBuf],
    pub ids: &'a ids::ConfigIds, pub off: &'a off::OffRecords, pub live: &'a [LiveSession],
    pub profiles: &'a [(String, String)], pub scratch: &'a Path,
    pub provenance: &'a dyn Fn(&Path) -> Result<ConfigProvenance, String>,
    pub rulings: Option<&'a rulings::Rulings> }                       // P8-T14
```

`OverviewDeps::rulings` is `Some(&state.rulings)` in the app's `config_overview` and `None` in
`config_stamps`; with `Some(r)`, `overview_with` calls `record(r, folder, &ruled)` just before it
answers, `ruled` the canonical settings file, level and line of each level it marked read-only
(P8-T14 wires it, and passes each write's target level to `refusal`; the editor's `refused`
closure takes the level from `config_route`'s entry). `ConfigDeps`, `ConfigProvenance`, `Preview`,
`ConfigSaved` and `Backup` are as P8-T14
and P8-T02 declare them.

## Tests

`app/src-tauri/tests/config_rulings.rs` and `config_deleted.rs`, over temporary config folders,
known folders and a fake `Consent`, with the provenance as a closure:

- `ruled_user_level_refuses_every_path`: with the user level ruled `TEXT_OTHER_CONFIG_DIR`, a
  form preview answers the line as a problem with no preview id; `save_with` of a preview made
  before the ruling answers it as an `Err`; `hook_set_on_with`, `new_with`, `delete_with`,
  `restore_with` and `editor_save_routed` of a user-level `CLAUDE.md` and of `settings.json` answer
  it; no file changes and no backup is made; the fake `Consent` is never asked.
- `same_file_project_level_is_refused`: a known folder that is the home folder, whose project file
  is the user file, refuses project-level writes with `TEXT_SAME_FILE`, of the project settings
  file and of the project's `CLAUDE.md`; a `Local` write of that folder's `settings.local.json`
  lands.
- `same_file_leaves_the_user_level_writable`: after the overview of that home folder records
  `TEXT_SAME_FILE`, a user-level form preview, `hook_set_on_with` and `editor_save_routed` of
  `<config>/settings.json`, and `deleted_with`'s user-level records, are not refused, and
  `editor_open_routed` with `editor_open`'s closure opens the file writable.
- `user_ruling_clears_from_any_overview`: an overview of folder A whose provenance names a user
  file outside the config directory rules the user level; an "Everywhere" overview (or one of
  folder B) whose provenance names `<config>/settings.json` clears it, and user-level writes land
  without folder A being read again; folder A's own `TEXT_SAME_FILE` entry, when it has one, stays;
  an overview of folder B whose provenance answers `Err` clears it too.
- `a_ruling_clears_with_the_next_overview`: `overview_with` with `rulings: Some(&r)` and a
  provenance naming a user file outside the config directory records the ruling, and the writes
  above are refused; a second overview of the same folder whose provenance names
  `<config>/settings.json` clears it and lets them through; `record` with an empty list does the
  same; an overview with `rulings: None` records nothing.
- `ensure_asks_once_before_any_overview`: `ensure_with` and then a write, done twice before any
  `record` (as the commands' `ensure_rulings` does), call the provenance closure once when it
  answers, and the second write is refused by the ruling the first `ensure_with` recorded.
- `failed_provenance_leaves_the_level_writable`: an `Err` records nothing, and the write lands as
  in 0.11.0.
- `ruled_files_open_read_only_in_the_editor`: `editor_open_routed` of a ruled file, with
  `refused` = `|p| config_route(p, &roots, known).and_then(Result::ok).and_then(|e| refusal(&rulings,
  p, e.level)).map(str::to_string)` as `editor_open` builds it, answers it
  read-only with the line; `editor_save_routed` of the same id answers the line as an `Err`.
- `deleted_files_are_listed_from_their_records`: after `delete_with` and its save, and a new
  `ConfigState` over the same backups folder (a restart), `deleted_with` lists the file with its
  backups, newest first; a file that exists again is not listed.
- `deleted_list_is_capped`: `MAX_DELETED_LISTED` and one more records list `MAX_DELETED_LISTED`.
- `files_outside_the_roots_are_not_listed`: a record whose path is in a folder no longer known, or
  under a ruled level, is left out.
- `restore_deleted_creates_through_the_write_rule`: the preview's diff adds the whole text; saving
  creates the file with the backup's bytes, inside its root, its folders made one level at a time.
- `restore_deleted_conflicts_when_a_file_appeared`: a file created between the preview and the save
  answers `Conflict` and is left untouched.
- `restore_deleted_asks_for_code`: a backup holding a hook asks the native confirmation with the
  hook's command; Cancel writes nothing.
- `restore_deleted_refuses_bypass`: a backup setting `permissions.defaultMode` to
  `bypassPermissions` is refused with Plan 8's line.

## Steps

- [ ] Test author (blind): the tests above, from this file and the spec.
- [ ] Implement until green; `cargo xtask check`.
- [ ] Commits `test(P8-T16): …` and `feat(P8-T16): …`; review; set this task `done`.
