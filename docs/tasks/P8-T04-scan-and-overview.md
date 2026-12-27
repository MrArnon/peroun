---
id: P8-T04
title: "Scan and overview"
plan: plan-8-agent-configuration
status: done
depends_on: [P8-T03]
test_commit: 43c974ca1df669f90e51887435b2636cbcfefcb1
feat_commit: a74b621db0c2de769ac0af95f2ee6fcc7319a2e9
---

# P8-T04: Scan and overview

Lane C, branched from lane A's reviewed P8-T03 commit. Plan:
`docs/plans/plan-8-agent-configuration.md`; spec Sections 1 to 3. It finds every level's files and
answers the view's one read: levels, items with ids, masked settings, effective values with their
level, and the command line level.

## Files

- Modify: `crates/peroun-config/src/scan.rs`, `app/src-tauri/src/config/overview.rs` (the stubs'
  bodies; the `config_overview` and `config_stamps` commands are P8-T02's frozen wrappers in
  `config/mod.rs`, which call `overview_with` and `stamps_with`)
- Tests: new `crates/peroun-config/tests/scan.rs`, `app/src-tauri/tests/config_overview.rs`; both
  build their trees under a temporary folder with a synthetic `Env`. The test author deletes lane
  C's stub tests, `crates/peroun-config/tests/smoke_c.rs` and `app/src-tauri/tests/config_stubs_c.rs`,
  in the `test(P8-T04)` commit (spec Decision 53)
- Changelog: none (the view shows it from P8-T08)

## Behaviour

- **What is scanned.** `scan(roots)` finds, per level, the files of the spec's Locations table as
  P8-S1 confirmed them: managed (`managed-settings.json` and `CLAUDE.md` in the first managed folder
  that exists), user (`<config>/settings.json`, `<config>/CLAUDE.md`, `agents/*.md`,
  `commands/**/*.md`, `skills/<name>/SKILL.md`, `output-styles/*.md`), project
  (`<project>/.claude/settings.json`, `<project>/CLAUDE.md`, `<project>/.claude/CLAUDE.md`, the same
  four folders under `<project>/.claude/`, and the files of `memory_dir(config, project)` as kind
  `Memory` at level `Project`) and local (`.claude/settings.local.json`, `CLAUDE.local.md`); and the
  rules folders, which P8-S1's E1 ruled in: `<config>/rules/**/*.md` at level `User` and
  `<project>/.claude/rules/**/*.md` at level `Project`, kind `Instructions`, named by their path
  under `rules/` (`rules_folders_follow_the_probe`). `memory_dir` is given the project's canonical
  folder. Only regular files
  with the names above count; `CLAUDE.md.bak` and a skill folder without `SKILL.md` do not. On
  macOS and Windows the names compare without regard to case (`claude.md`, `skill.md`).
- **Names.** An agent's, output style's or memory file's name is its file name without `.md`; a
  skill's its folder name; a command's its path under `commands/` without `.md`, folders joined
  with `:` (`review:deep`), at most `MAX_LIST_DEPTH` folders deep. Settings and instruction files
  are named by their file name. Names are kept as the system gives them; a name that is not valid
  Unicode is shown lossily and the item is read-only.
- **Descriptions and problems.** The first `MAX_FRONT_MATTER_BYTES` of each Markdown item go through
  `front_matter`: `description` is cut to `MAX_DESCRIPTION_CHARS`, with control and hidden
  formatting characters removed (`peroun_cli::text::clean` rules), or `None`; a front matter error
  becomes the item's `problem`.
- **Caps.** At most `MAX_ITEMS_PER_KIND` items of one kind at one level (the rest counted in
  `truncated`), `MAX_SCAN_ENTRIES` folder entries read per level (then reading stops and the rest is
  counted as truncated), `MAX_MEMORY_FILES` memory files. An entry that cannot be read is counted in
  `unreadable`, never an error.
- **Links.** Entries are read with `symlink_metadata`. A file that is a link whose canonical target
  lies outside its link root is listed with `outside: true`; a folder that is such a link is not
  read and counts as unreadable. A link inside the root is followed once. The link roots are the
  write roots (spec Section 8): the config directory for the user level and project memory,
  `<project>/.claude/` for the project and local files there, and each of `<project>/CLAUDE.md`
  and `<project>/CLAUDE.local.md` its own root (a link there to any other file is `outside`).
- **Order and shadowing.** Items sort by kind, then name (case-insensitive, then bytes).
  `shadowed(items)` marks each agent, command, skill or output style whose kind and name also exist
  at a level that wins by P8-S1's E2 (agents and output styles: project over user; commands and
  skills: user over project) with that level.
- **The stamp.** `stamp(roots)` walks the same entries as `scan`, within its caps, with
  `symlink_metadata` only, and answers the hex SHA-256 of every path's bytes, size and modification
  time in walk order; it opens and parses nothing.
- **The overview.** `overview_with(deps, folder)`:
  - a folder must pass `check_known` (`TEXT_NOT_KNOWN` otherwise); `None` is "Everywhere", which
    has the managed and user levels only; the roots are `roots(deps.env, folder)`, and `deps.env`
    is the agent host's (the command passes `AgentHost::agent_env`, never `Env::current()`);
  - each item gets an id from `deps.ids.issue(ConfigEntry { path, level, kind, folder })`, and its
    `readOnly`: `TEXT_MANAGED` for managed items, `TEXT_LINKS_OUT` for `outside` ones, `None`
    otherwise;
  - each level's settings file is read up to `MAX_SETTINGS_BYTES` and parsed; its `SettingsView`
    holds its `itemId` (issued even when the file is absent, so hooks and records can name it),
    `baseHash` (the SHA-256 of its bytes, `None` when absent), one `SettingRow` per leaf key path
    (an object's members recursively; a list as one row; each `env` variable a row) with the value
    from `mask`: `hidden` when it became `MASK`, `partly` with its text when it holds `MASK`, else
    `plain`; `secret` true when any value is `hidden` or `partly`, and `problem` for a file that is
    too large, does not parse or sets a key twice (then no rows);
  - the provenance comes from `deps.provenance(cwd)`, `cwd` the folder, else `deps.scratch` (an
    empty folder, never the home folder); for Everywhere the `project` and `local` tiers are
    dropped. Each tier maps to a level (`user`, `project`, `local`; `flag` to command line;
    `managed` and `policy` to managed; others are left out); two tiers naming the same canonical
    file are one, at the lower level, and the higher level's `readOnly` is `TEXT_SAME_FILE`; when
    the `user` tier names a file outside `roots.config`, the user level's `readOnly` is
    `TEXT_OTHER_CONFIG_DIR`. A key path's winner is the highest level whose tier sets it or a
    prefix of it, in the order managed, command line, local, project, user; a row is `overridden`
    when its value is one value (not a list, not under `hooks`) and its level is not the winner;
    `effective` holds one row per key path set anywhere, the winner's (masked). The Model section's
    effective row is `env.ANTHROPIC_MODEL`'s winner when any level sets it, else `model`'s, and the
    other one shows `overridden`. When `provenance` answers an error, the winners come from the
    files in the same order and `provenance` is `TEXT_FALLBACK`, else `null`;
  - `allHooksOff` lists every level whose file sets `disableAllHooks: true` (one merged setting,
    which the view shows with these levels); `hooks` comes from `peroun_config::hooks::hooks_of`
    per level, each row's `id` `<that level's settings item id>/<hook key>`, `command` through
    `mask_words` and `commandHidden` when that changed it, and the records of `deps.off.rows`,
    each `<settings item id>/off-<key>` with `on: false` (lane B's; until it merges they are empty,
    and P8-T12 checks the composition); `status` is `deps.off.status()`;
  - `commandLine` is the newest open session of the default agent (`agentId` absent) whose folder
    is the chosen folder or inside it: its `model` and `permission_mode`, and its profile's name
    from `deps.profiles` (`None` when it has none), else `None`.
- **Stamps.** `stamps_with(deps, folder)` checks the folder as the overview does and answers
  `stamp(roots)`; it never calls `deps.provenance`.
- **The commands.** `config_overview(folder)` and `config_stamps(folder)` run off the main thread
  with the agent host's `agent_env`, `known_folders`, the state's ids and records, the host's live
  sessions, the profiles' ids and names, `<temp>/config-everywhere` (made empty, `0700`) and
  `provenance::resolve`.

## Interfaces

From P8-T02, copied:

```rust
// peroun-config
pub struct Roots { pub config: PathBuf, pub managed: Vec<PathBuf>, pub project: Option<PathBuf> }
pub fn roots(env: &peroun_paths::Env, project: Option<&Path>) -> Roots;          // locations
pub fn memory_dir(config: &Path, project: &Path) -> PathBuf;                      // locations
pub struct Found { pub level: Level, pub kind: ItemKind, pub name: String, pub path: PathBuf,
    pub description: Option<String>, pub problem: Option<String>, pub outside: bool }
pub struct Scan { pub items: Vec<Found>, pub truncated: usize, pub unreadable: usize }
pub fn scan(roots: &Roots) -> Scan;                                               // scan
pub fn shadowed(items: &[Found]) -> Vec<Option<Level>>;                            // scan
pub fn stamp(roots: &Roots) -> String;                                            // scan
// host
pub struct ConfigEntry { pub path: PathBuf, pub level: Level, pub kind: ItemKind,
    pub folder: Option<PathBuf> }
impl ConfigIds { pub fn issue(&self, entry: ConfigEntry) -> String; pub fn pin(&self, id: &str);
    pub fn entry(&self, id: &str) -> Option<ConfigEntry>; }
impl OffRecords { pub fn rows(&self, level: Level, folder: Option<&Path>) -> Vec<OffRecord>;
    pub fn status(&self) -> Option<String>; }
pub struct OverviewDeps<'a> { pub env: &'a Env, pub known: &'a [PathBuf],
    pub ids: &'a ids::ConfigIds, pub off: &'a off::OffRecords, pub live: &'a [LiveSession],
    pub profiles: &'a [(String, String)],                          // (profile id, name)
    pub scratch: &'a Path,                                         // Everywhere's empty folder
    pub provenance: &'a dyn Fn(&Path) -> Result<ConfigProvenance, String> }
pub fn overview_with(deps: &OverviewDeps, folder: Option<&str>) -> Result<ConfigOverview, String>;
pub fn stamps_with(deps: &OverviewDeps, folder: Option<&str>) -> Result<String, String>;
```

Also used, copied from P8-T02 and P8-T03:

```rust
pub struct Hook { pub key: String, pub occurrence: usize, pub event: String, pub matcher: Option<String>,
    pub kind: String, pub command: Option<String>, pub timeout: Option<u32>,
    pub group: usize, pub index: usize, pub json: Value, pub editable: bool }
pub fn hooks_of(level: Level, folder: Option<&Path>, value: &Value) -> Vec<Hook>;  // P8-T06's; a stub here
pub fn mask(value: &Value) -> Value;
pub fn mask_words(text: &str) -> String;       // Plan 3's word rule, whitespace kept
pub fn front_matter(text: &str) -> Result<Option<FrontMatter>, String>;
pub struct OffRecord { pub key: String, pub level: Level, pub folder: Option<PathBuf>,
    pub event: String, pub matcher: Option<String>, pub json: serde_json::Value, pub off_ms: u64 }
```

Lane C branches from P8-T03, so `hooks_of` lists nothing and `OffRecords` holds no record in its
tests; the overview's hook and record rows are tested end to end in P8-T12. Also used:
`LiveSession` with `model`, the shared types `ConfigOverview`, `LevelInfo`, `ConfigItem`,
`SettingsView`, `SettingRow`, `Masked`, `HookRow`, `ConfigProvenance`, and the lines
`TEXT_NOT_KNOWN`, `TEXT_MANAGED`, `TEXT_LINKS_OUT`, `TEXT_FALLBACK`, `TEXT_SAME_FILE`,
`TEXT_OTHER_CONFIG_DIR`.

## Tests

- `items_of_every_kind_and_level`: a synthetic tree with every file of the Behaviour list at every
  level gives each item once, with its level, kind and name; decoys are not listed.
- `commands_carry_their_namespace`: `commands/review/deep.md` is `review:deep`; a file five folders
  deep is not listed.
- `skills_are_folders_with_skill_md`: a folder with `SKILL.md`, one without, and a `SKILL.md` at the
  top of `skills/`.
- `memory_files_are_listed_per_project`: files under the project's memory folder only, at level
  `Project`.
- `scan_caps_hold`: `MAX_ITEMS_PER_KIND`, `MAX_SCAN_ENTRIES` and `MAX_MEMORY_FILES` at N and N + 1,
  with the counts.
- `unreadable_entries_are_counted` (Unix): a folder without read permission.
- `links_outside_a_root_are_read_only` (Unix; on Windows a junction, and a file link when links
  can be made): a file linking out is `outside`, a folder linking out is not read, a link inside is
  followed; `<project>/.claude/agents/x.md` linking to `<project>/docs/x.md` is `outside`, as the
  write rule would refuse it.
- `names_ignore_case_where_the_system_does` (macOS and Windows): `claude.md` and `skills/a/skill.md`
  are found; on Linux they are not.
- `descriptions_are_cleaned_and_cut`: a description with U+202E and a control character, and one
  past `MAX_DESCRIPTION_CHARS`; a broken front matter gives the problem.
- `shadowed_items_name_the_winner`: an agent at user and project level (the user's is shadowed by
  the project's), and a command at both (the project's is shadowed by the user's).
- `rules_folders_follow_the_probe`: `<config>/rules/a.md` and `<k>/.claude/rules/b/c.md` are listed
  as instructions at their levels, named `a` and `b/c`; a file outside `rules/` is not.
- `overview_shapes`: the overview of a two-level tree in JSON matches the spec's types.
- `overview_masks_settings`: a settings fixture with secret names and values gives `Hidden` rows and
  `secret: true`.
- `overview_needs_a_known_folder`: an unknown folder and a relative path answer `TEXT_NOT_KNOWN`.
- `effective_rows_name_their_level`: a fake provenance where project sets `model` and user sets it
  too gives the project row as effective and the user row overridden; lists are never overridden.
- `provenance_missing_falls_back_to_the_documented_order`: a provenance error gives the same winners
  from the files and `TEXT_FALLBACK`.
- `command_line_level_from_the_live_session`: a default-agent session in the folder gives its model,
  mode and profile name (from `profiles`); an ACP session or a session elsewhere gives `None`.
- `config_dir_follows_the_agent_env`: an `Env` whose `CLAUDE_CONFIG_DIR` names a folder (as only a
  login shell would set it) puts the user level there; nothing under the synthetic home's
  `.claude` is read.
- `another_config_dir_is_read_only`: a provenance whose user tier names a file outside the config
  directory makes the user level read-only with `TEXT_OTHER_CONFIG_DIR`.
- `everywhere_resolves_at_a_scratch_folder`: `provenance` is called with `scratch`, never the home
  folder, and the project and local tiers it answers are not shown.
- `same_file_tiers_show_once`: a known folder that is the synthetic home, whose
  `.claude/settings.json`
  is the user file, shows it at the user level only and the project level `TEXT_SAME_FILE`.
- `env_model_outranks_model`: `env.ANTHROPIC_MODEL` at user level and `model` at project level give
  the user variable as the effective model and the project `model` overridden.
- `partly_masked_values_are_marked`: a status line with an embedded token is `partly`, a secret
  value `hidden`, a plain value `plain`.
- `all_hooks_off_lists_every_level`: `disableAllHooks` at user and local level lists both.
- `stamps_change_only_with_files`: the same tree gives the same stamp; touching, growing, adding or
  removing a file changes it; `stamps_with` never calls `provenance`.
- `overview_never_answers_a_secret`: the overview's JSON for the secret fixtures holds none of their
  values.
- Test support: the `test(P8-T04)` commit deletes lane C's stub tests,
  `crates/peroun-config/tests/smoke_c.rs` and `app/src-tauri/tests/config_stubs_c.rs`, whose stubs
  this task fills, so they would turn red.

## Steps

- [ ] Test author (blind): the tests above, from this file and the spec; delete lane C's two stub
  tests in the same commit.
- [ ] Implement `scan.rs` and `overview.rs` until green; `cargo xtask check`.
- [ ] Commits `test(P8-T04): …` and `feat(P8-T04): …`; review; set this task `done`.
