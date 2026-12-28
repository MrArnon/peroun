---
id: P8-T20
title: "Skill files, imports and keyboard settings"
plan: plan-8b-agent-configuration-follow-up
status: done
depends_on: [P8-T19]
test_commit: 3caf31bda24c397d16389ceec4ea9d0b6c049f9f
feat_commit: fd220ce45cbf2b8f20b55241f0aa9212a99a8d5a
---

# P8-T20: Skill files, imports and keyboard settings

Lane C, after P8-T19. Plan: `docs/plans/plan-8b-agent-configuration-follow-up.md`; spec Section 2
and the Imports and Keyboard settings tables as P8-S2's E4 and E9 ruled them. A skill's other
files and an instruction file's imports are listed, and `keybindings.json` joins the config files.

## Files

- Modify: `crates/peroun-config/src/{scan,imports}.rs`, `app/src-tauri/src/config/{overview,write,
  files}.rs`
- Tests: new `crates/peroun-config/tests/{skill_files,imports}.rs` (the imports tests read
  `fixtures/config/imports/`), `app/src-tauri/tests/{config_skill_files,config_imports}.rs`
- Changelog: `changelog.d/config-skill-files-and-imports.added.md` ("The configuration view lists
  a skill's other files, the files an instruction file imports, and the keyboard settings.")

## Behaviour

- **Skill files** (`scan.rs`). `skill_files(skill_dir, root)` lists every file below `skill_dir`
  but its `SKILL.md`, folders at most `MAX_SKILL_DEPTH` deep, sorted by path, at most
  `MAX_SKILL_FILES` (the second number counts the rest); a file or folder that is a link whose
  target lies outside `root` is `outside`; `.git` folders are skipped. `name` is the path below the
  skill folder with `/` separators.
- **Imports** (`imports.rs`). `import_specs(text)` answers, in order, each `@` that starts a word
  (at the line's start or after whitespace) and is followed by a path (to the next whitespace not
  escaped by a backslash; a backslash before a space keeps the space in the path and is dropped,
  P8-S2's E4),
  outside inline code spans (backtick runs of matching length) and fenced blocks (``` or `~~~`,
  three or more), with trailing `.`, `,`, `;`, `:` and `)` dropped; the spec without `@`, cut to
  `MAX_PATH_CHARS`. `follow(file, home, read)` reads `file` through `read`, resolves each spec
  (`~/` from `home`, absolute as is, else relative to the file's folder; lexically, links not
  followed here), and recurses breadth first up to `MAX_IMPORT_DEPTH` hops and `MAX_IMPORTS` imports
  in all; a path already listed is listed again once with `repeat` and not followed. `read`
  answers `Text` (`found`, its specs followed), `Missing` (not `found`) or `Skipped` (`skipped`:
  listed, never followed, `found` false and not shown). `depth` is 1 for the file's own imports.
- **Rows** (`overview.rs`). Each skill item gets its files as `ConfigItem`s of kind `SkillFile`,
  `parent` the skill's id, ids from `deps.ids` (entries of kind `SkillFile` at the skill's level and
  folder, or, when a file's link reaches another kind of file inside the level, the entry its
  canonical path routes to, with that kind and level), `readOnly` Plan 8's links line when
  `outside`. Each instruction item (and each rules file) gets its imports: kind `Instructions`,
  `parent` the importing item's id (an import's own imports name it), `import_spec` the spec,
  `problem` `TEXT_IMPORT_MISSING` when not found or
  `TEXT_IMPORT_REPEAT` when repeated, and `path` through `masked_path` as its name is. A routed
  import (its path has a `config_route` entry) gets its id from `deps.ids` as any config file,
  unless it is repeated: a repeated import gets a fresh `imp-<n>` id with no `readOnly`, and the
  view offers it no Open and no imports (spec amendment 3 of the final review). Any other import
  has `readOnly` `TEXT_IMPORT_OUTSIDE` and the id `imp-<n>` (numbered in the overview's order,
  stored nowhere), never a `deps.ids` id: `open_with` answers `TEXT_IMPORT_OUTSIDE` for any
  `imp-` id, and every id-based write path answers its unknown-item line (P8-T14). `import_spec`
  is the spec through `mask_words`, so a token written as an import shows `•••`. `home` is the
  agent host's home. The overview's `read` decides in two steps:
  - lexically first, with no file-system call: the path with `.` and `..` folded is inside when it
    lies under a config root of the overview's `Roots` or the known folder, each compared twice,
    as `Roots` gives it (from the agent host's environment, not resolved) and in canonical form,
    so a `~/.claude` that is a link, macOS's `/var` that resolves to `/private/var` and Windows's
    `\\?\` prefix all still match. The comparison is component-wise, after the `\\?\` prefix
    is removed as `links::is_inside` removes it, with case ignored on Windows (a private helper
    in `overview.rs`, since `is_inside` keeps case). Else it answers `Skipped` without opening it,
    asking whether it exists or resolving a link in it, so an instruction file cannot make Peroun
    read, or report the presence of, a file under the home folder; the row shows only
    `TEXT_IMPORT_OUTSIDE`;
  - an inside path that is not Markdown (its extension other than `.md`, case ignored; P8-S2's E4
    found the agent loads any text file, and Decision 35 keeps Peroun to Markdown) answers
    `Skipped` too, without being read: it is listed, opens as its route says, and is never followed,
    so an `@` spec cannot make Peroun read `<config>/.credentials.json`, a transcript or a binary;
  - only a lexically inside path is canonicalised; when the canonical path leaves the roots and the
    known folder (a link pointing out), it answers `Skipped` too and is not read; else
    `config_route` decides its route, and the read is `peroun_edit`'s text load bounded by
    `TEXT_LIMIT`, counted against
    `MAX_IMPORT_BYTES_TOTAL` for the whole overview: once a read would pass it, that read and every
    later one answer `Skipped`, and the overview's status gains `TEXT_IMPORT_BUDGET` once ("Imports
    past 16 MiB were listed, not read").
  `<config>/keybindings.json`, when present, is a user-level item of kind `Keybindings`, name
  `keybindings.json`; the scan's walker lists it (this task's change; P8-T14 leaves the walker
  as Plan 8 has it), so Plan 8's `stamp` (the view's 5 s refresh), P8-T14's `walk_paths` and lane
  D's `stamps` all see it once both lanes merge (P8-T26's `outside_keybindings_change_is_not_announced`).
- **Routing** (`write.rs`). `config_route` names any file in a `skills/<name>/` folder of a level
  that is not Markdown as `SkillFile` (Markdown as Plan 8 does), and `<config>/keybindings.json` as
  `Keybindings`. A `SkillFile` save runs the write rule's roots, hash check, writer lock, backup,
  `watch.wrote` and notices (category `Skills`), and no code-key, guard or front-matter check, so no
  native dialog. A `Keybindings` save checks the text parses (Plan 8's parser, size, depth,
  duplicate keys); no member is a code key (P8-S2's E9: `command:<name>` runs a slash command as
  if typed), and its category applies now, so the save adds no restart notice.
  Ordinary files (no route) save as before.
- **New** (`files.rs`). `new_with` for kind `Keybindings` at the user level creates
  `keybindings.json` with `{}\n` (refused when it exists); at any other level it answers "Keyboard
  settings live at the user level only". There is no "New…" for `SkillFile`.

## Interfaces

Copied verbatim from P8-T14 and Plan 8:

```rust
pub struct SkillFile { pub name: String, pub path: PathBuf, pub outside: bool }  // scan.rs
pub fn skill_files(skill_dir: &Path, root: &Path) -> (Vec<SkillFile>, usize);
pub struct Import { pub spec: String, pub path: PathBuf, pub from: PathBuf, pub depth: usize,
    pub found: bool, pub repeat: bool, pub skipped: bool }                       // imports.rs
pub enum ImportRead { Text(String), Missing, Skipped }
pub fn import_specs(text: &str) -> Vec<String>;
pub fn follow(file: &Path, home: &Path, read: &dyn Fn(&Path) -> ImportRead) -> Vec<Import>;
pub fn walk_paths(roots: &Roots, shared: bool, limit: usize)
    -> Vec<(PathBuf, Level, ItemKind, std::fs::Metadata)>;                 // P8-T14
pub fn mask_words(text: &str) -> String;                                          // Plan 8
pub fn overview_with(deps: &OverviewDeps, folder: Option<&str>) -> Result<ConfigOverview, String>;
pub fn config_route(path: &Path, roots: &Roots, known: &[PathBuf])
    -> Option<Result<ConfigEntry, &'static str>>;                                  // Plan 8
pub fn editor_save_routed(deps: &ConfigDeps, id: &str, text: &str, base_hash: &str,
    ends: WriteEnds) -> Result<SaveOutcome, String>;
pub fn open_with(deps: &ConfigDeps<'_>, item_id: &str) -> Result<String, String>;
pub fn new_with(deps: &ConfigDeps<'_>, target: &ConfigTarget, kind: ItemKind, name: &str)
    -> Result<Preview, String>;
pub fn save_with(deps: &ConfigDeps<'_>, preview_id: &str) -> Result<ConfigSaved, String>;
pub fn delete_with(deps: &ConfigDeps<'_>, item_id: &str) -> Result<Preview, String>; // Plan 8
pub fn backups_with(deps: &ConfigDeps<'_>, item_id: &str) -> Result<Vec<Backup>, String>;
pub fn restore_with(deps: &ConfigDeps<'_>, item_id: &str, backup_id: &str)
    -> Result<Preview, String>;
pub fn forget_backups_with(deps: &ConfigDeps<'_>, item_id: &str) -> Result<(), String>;
pub struct ConfigEntry { pub path: PathBuf, pub level: Level, pub kind: ItemKind,
    pub folder: Option<PathBuf> }                                                 // config/ids.rs
impl Watch { pub fn wrote(&self, path: &Path); }                                  // P8-T14
```

## Tests

- `skill_files_are_listed_and_capped` (`crates/peroun-config/tests/skill_files.rs`): a skill with
  `scripts/check.sh`, `ref/a.md` and `SKILL.md` lists the first two by name; `MAX_SKILL_FILES` and
  one more list `MAX_SKILL_FILES` and count 1; a file `MAX_SKILL_DEPTH` folders deep is listed and
  one deeper is not.
- `skill_file_links_out_are_read_only`: a link to a file outside the root is `outside`.
- `import_specs_skip_code` (`crates/peroun-config/tests/imports.rs`): `@a.md` in prose is found; in
  `` `@b.md` ``, in a ``` block and a `~~~` block it is not; a word with `@` inside it, as in an
  address, is not; `@c.md.` drops the dot; `@sub\ dir/d.md` is the one spec `sub dir/d.md` and
  `@sub dir/d.md` the spec `sub`.
- `imports_follow_relative_home_and_absolute`: from the fixture tree, `@rel.md`, `@~/home.md` and
  an absolute path resolve against the importing file's folder, the given home and as is.
- `import_depth_and_count_caps`: a chain of `MAX_IMPORT_DEPTH` hops lists every file and one more
  hop is not followed; `MAX_IMPORTS` and one more imports list `MAX_IMPORTS`.
- `import_cycles_are_listed_once`: `a → b → a` lists `b` and then `a` with `repeat`, and stops.
- `missing_imports_are_marked`: a spec to no file is listed with `found: false`.
- `skipped_imports_are_not_followed`: a `read` that answers `Skipped` for one path lists it with
  `skipped` and never asks `read` for the paths its text would name; in the overview, an inside
  `@~/.claude/.credentials.json` and an `@notes.txt` holding an `@` spec are listed, never read
  (a counting `read` wrapper sees no call for them) and their specs not followed.
- `overview_lists_skill_files_and_imports` (`app/src-tauri/tests/config_imports.rs`): over a
  temporary config directory and project, the overview's items hold the skill's files with
  `parent`, and the project `CLAUDE.md`'s imports with `parent`, `importSpec` and their lines.
  Two more cases, on all three hosted systems: a config directory reached through a link (a
  directory link on Windows, skipped with a note when the runner cannot make one), whose
  `@~/.claude/rules/x.md` is read and followed; and a home given in a form that is not canonical
  (a temporary folder as the environment names it, `/var/…` on macOS, a differently cased path on
  Windows), whose `~/` import under the config directory is read and followed.
- `outside_imports_do_not_open`: an import of a file outside every root has
  `TEXT_IMPORT_OUTSIDE` and an `imp-` id, and `open_with` of its id answers the line.
- `outside_imports_are_not_read`: an outside import whose file imports a second file lists the
  first with `TEXT_IMPORT_OUTSIDE` and no `problem`, and the second not at all; an outside path
  that does not exist looks the same as one that does; a link under the known folder that points
  outside (Unix), whose target imports a second file, is listed with `TEXT_IMPORT_OUTSIDE`, its
  target is not read and the second file is not listed.
- `unrouted_import_ids_are_never_written`: an import of `<config>/notes/x.md` (inside the config
  directory, no route) and one of a known folder's `docs/a.md` have `imp-` ids;
  `deps.state.ids.entry` of each is `None`; `delete_with`, `backups_with`, `restore_with` and
  `forget_backups_with` of each answer `GONE`; no file or backup changes (P8-T21 covers the key
  move).
- `import_specs_are_masked`: `@~/sk-fake-0123456789abcdef.md` lists its `importSpec` with `•••`.
- `import_reads_are_budgeted`: imports totalling `MAX_IMPORT_BYTES_TOTAL` are all read; one byte
  more leaves the last one `skipped` and the status holds `TEXT_IMPORT_BUDGET` once.
- `keybindings_reach_the_stamp`: changing `keybindings.json`'s size changes `stamp`, and
  `walk_paths` lists it as `Keybindings`.
- `skill_files_route_and_save_with_a_backup` (`app/src-tauri/tests/config_skill_files.rs`):
  `editor_save_routed` of `<config>/skills/demo/scripts/check.sh`, opened from the view and from
  the file tree, writes it and leaves a backup of the old bytes.
- `skill_file_saves_ask_nothing`: a fake `Consent` records no call, even for a script that adds a
  command line.
- `skill_file_saves_announce_skills`: the `announce` closure gets one `Written` of kind `SkillFile`
  with category `Skills`.
- `keybindings_are_listed_checked_and_backed_up`: the file is a user-level `Keybindings` item; a
  save of text that does not parse answers `invalid`; a valid save is backed up first.
- `keybindings_new_starts_empty`: `new_with` creates `{}` and a line end; a second answers Plan 8's
  "A file of that name exists"; a project level answers the user-level line.
- `ordinary_files_still_save_as_before`: `<config>/notes.txt` and a known folder's `src/a.rs` save
  through Plan 5's rule with no backup.

## Steps

- [ ] Test author (blind): the tests above, from this file, the spec and the fixtures.
- [ ] Implement until green; `cargo xtask check`.
- [ ] Commits `test(P8-T20): …` and `feat(P8-T20): …`; review; set this task `done`.
