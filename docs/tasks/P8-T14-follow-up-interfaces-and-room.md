---
id: P8-T14
title: "Follow-up interfaces and room"
plan: plan-8b-agent-configuration-follow-up
status: done
depends_on: [P8-S2]
test_commit: 949e7d31c5cba950ddf93cb74e8489be283cda72
feat_commit: 1f87623ce1d321d35289aadae8f49c105be338ca
---

# P8-T14: Follow-up interfaces and room

Lane 0, after P8-S2. Plan: `docs/plans/plan-8b-agent-configuration-follow-up.md`; spec
`docs/specs/2027-01-03-agent-configuration-follow-up.md` (Interfaces, Limits). It lands every
interface of Plan 8b as types, constants, stubs, command registrations, wiring and a slot, so the
six lanes never edit a shared file or a caller in another lane's file. It adds no feature a user
sees: every new command answers `NOT_AVAILABLE` until its lane replaces the stub, and the new tab
is a placeholder.

After this task the files the plan's "Frozen after P8-T14" names are frozen.

## Files

- Modify: `crates/peroun-config/src/{lib,limits,applies,hooks,scan}.rs` (modules declared; new
  kinds, category, limits and lists; `HookShell` and `run_shell` with the stub body below;
  `SkillFile` and `skill_files` as a stub; `walk_paths`, real), `crates/peroun-cli/src/plugins.rs`
  (`Plugin.install_path`, parsed from `installPath`, never serialised, its `Debug` printing only its
  length), `app/src-tauri/src/config/{mod,types,previews,confirm,consent,overview,write,files,
  hooks,run,backups}.rs` (the commands, types, `Then::MoveKey`, `run_text(command, shell)`,
  `NativeConsent::confirm_run`'s `shell`, `Backups::replace`, and the wiring below; in `run.rs`'s
  own unit test `the_group_ends_with_the_shell` the `Shell` literal gains `label`),
  `app/src-tauri/src/editor/save.rs` (the open's
  `refused` argument and the two commands' rulings, nothing else; coordinated with Plan 5b),
  `app/src-tauri/src/extensions/{commands,core}.rs` (`plugin_list_now`, nothing else),
  `app/src-tauri/src/lib.rs` (the commands; `watch::start` in the setup),
  `app/src-tauri/src/state.rs` if `ConfigState` construction moves, `xtask/src/check.rs`
  (`test_home_env` adds `CODEX_HOME`, `COPILOT_HOME`, `VIBE_HOME`, `OPENCODE_CONFIG`,
  `GEMINI_CLI_HOME`, `GEMINI_CLI_SYSTEM_SETTINGS_PATH`, `GEMINI_CLI_SYSTEM_DEFAULTS_PATH`,
  `QWEN_HOME`, `QWEN_CODE_SYSTEM_SETTINGS_PATH`, `QWEN_CODE_SYSTEM_DEFAULTS_PATH`,
  `KIMI_CODE_HOME`), `crates/peroun-config/tests/env_guard.rs` (the same names, and
  the new test paths), every `ConfigDeps` construction (`config/mod.rs`, and in tests
  `config_common/mod.rs`, `config_hooks.rs`, `config_routing.rs`, `config_end_to_end.rs`,
  `config_hook_records.rs` and `config_run.rs` under `app/src-tauri/tests/`, the `keys` field
  `&NoKeys`) and the five fake `Consent`s there (the new `confirm_run` argument), the `Shell`
  literal in `app/src-tauri/tests/config_run_windows.rs` (it gains `label`), every caller of
  `editor_open_routed` (the new `refused` argument, `&|_| None` in tests), every `OverviewDeps`
  construction (`config/mod.rs:136,168`, and in tests `config_final_host.rs:406`,
  `config_end_to_end.rs:144`, `config_overview.rs:117,507,953` and `config_overview_fixes.rs:65`
  under `app/src-tauri/tests/`, the new `rulings` field `None`),
  `app/src-tauri/tests/config_types.rs`
  (the `ConfigItem` literal's new fields `None`, its key set and `ConfigSaved::Saved`'s gaining the
  new names, `warning` serialised as `null`; the test author edits it in `test(P8-T14)`),
  `app/ui/src/api.ts` (the shared types), `app/ui/src/config/{configApi,limits,types}.ts`,
  `app/ui/src/config/ConfigView.tsx` (the fourth tab rendering `OtherAgentsTabSlot`, nothing else),
  `app/src-tauri/src/profiles.rs` (`check_base_url` becomes `pub(crate)`, and
  `ProfileStore::read_secret`, nothing else), `app/src-tauri/src/agents/settings.rs`
  (`agents_infos`, below, nothing else), `typos.toml` if a new word needs it
- Create: `crates/peroun-config/src/{plugins,imports,others,stamps}.rs` (stubs with their types),
  `app/src-tauri/src/config/{diff,rulings,deleted,samples,plugin_items,move_key,watch,others}.rs`
  (`diff.rs` holds Plan 8's `line_diff`, `hunks_of` and their helpers moved from `write.rs` byte for
  byte; the rest stubs), `app/ui/src/config/{OtherAgentsTabSlot,OtherAgentsTab}.tsx` (the
  placeholder says "Not available yet"), `app/ui/lazy-chunks.d/OtherAgentsTab.json` (4)
- Tests, frozen with the task: `crates/peroun-config/tests/{limits_8b,walk_paths}.rs`,
  `crates/peroun-cli/tests/plugin_install_path.rs`, `app/src-tauri/tests/{config_types_8b,
  config_commands_8b,config_keys,config_wiring_8b}.rs`,
  `app/ui/tests/interfaces-8b/{api-wrappers.test.ts,slots.test.tsx,limits.test.ts}`;
  `xtask/tests/test_home.rs` and
  `crates/peroun-config/tests/env_guard.rs` extended
- Tests of the stubs, one file per lane, each owned by that lane and deleted by its first test
  author: `crates/peroun-config/tests/{smoke_8b_a,smoke_8b_c,smoke_8b_d,smoke_8b_e}.rs`,
  `app/src-tauri/tests/{config_stubs_8b_a,config_stubs_8b_b,config_stubs_8b_c,config_stubs_8b_d,
  config_stubs_8b_e}.rs`
- Changelog: none

## Behaviour

- **`peroun-config`.** `lib.rs` declares `plugins`, `imports`, `others` and `stamps` and re-exports
  their types. `ItemKind` gains `SkillFile` and `Keybindings`, and every `match` on it in Plan 8's
  code gets an arm: a `SkillFile` is never a settings file, has no front matter rules and its
  notices name "skills"; `Keybindings` is checked as JSON and named "keyboard settings". `Category`
  gains `Keybindings`, whose `applies` is `Now` (P8-S2's E9: a running session takes a change), and
  `changed` never answers it for a settings file. `limits.rs` holds every row of the spec's Limits
  table not marked (host) or (UI) and the lists `SECRET_ONLY_FILES` and `MOVABLE_KEYS`, as P8-S2
  ruled them. `hooks.rs` gains `HookShell`, `TEXT_RUN_UNKNOWN_SHELL`, `TEXT_RUN_UNKNOWN_EVENT` and
  `Hook::run_shell`, whose body is 0.11.0's host rule until lane A (a non-`command` hook, no
  command, an event outside `HOOK_EVENTS` or `args` refused with their lines; `shell` absent or
  `"bash"` is `Default`; any other `shell` refused with the crate's `TEXT_RUN_SHELL`, so Plan 8's
  tests stay green until lane A removes that line in P8-T15); `run_refusal` becomes
  `run_shell().err()`. The
  new modules are stubs with their full signatures: `scan_plugin` an empty `PluginScan`,
  `skill_files` none, `import_specs` and `follow` none, `other_files` none, `system_root` the real
  rule below, `masked_lines` the mask
  for the whole text with count 1, `stamps` none. `others::AGENT_FILES` is empty (lane E fills it).
  `others::system_root(env)` is real: `PROGRAMDATA` from `env` on Windows, `/Library/Application
  Support` on macOS, `/etc` on Linux; `other_files` takes it as an argument (the command passes
  it, tests a temporary folder), so no test stats the machine's system folders.
  `scan::walk_paths(roots, shared, limit)` is real and frozen inside lane C's `scan.rs`: it runs
  Plan 8's private `Walker::new(false)` (the walk `stamp` makes, no file opened) and answers each
  file the walk reaches with its level, kind and metadata, in walk order, and stops walking once it
  has answered `limit` files (P8-S2's M3: a poll of 64 folders at the scan's caps costs 1.9 s
  without the stop; Plan 8's `stamp` is unaffected); with `shared` false it skips the
  managed and user levels and walks only `roots.project`'s, so lane D's `stamps` walks the shared
  levels once per poll and each folder once (P8-T22). `stamps` filters it, so the two never drift.
  `stamp` is unchanged.
- **`peroun-cli`.** `Plugin.install_path` holds `installPath` when the row has one (a string of at
  most 4,096 characters without control characters, else `None`), marked
  `#[serde(skip_serializing)]`, so Plan 3's Plugins view never receives the absolute path;
  nothing else changes.
- **The host's types** (`config/types.rs`): the spec's new shared types (`PluginItems`,
  `DeletedFile`, `SampleSession`, `SessionSample`, `OtherLevel`, `OtherFile`, `OtherAgent`,
  `OtherAgents`, `OtherText`), `ConfigItem`'s `plugin`, `parent` and `import_spec` (all `None` in
  Plan 8's code paths), `HookRow.plugin`, `HookRun.shell` and `ConfigSaved::Saved.warning`, each
  serialised always, `null` when `None` (the TypeScript fields are optional, `?: … | null`, so Plan
  8's UI fixtures, which build these types without them, stay valid; the UI reads a missing one as
  `null`); the host's limits of the spec's table;
  the lines `TEXT_NOTICE_OUTSIDE`, `TEXT_NOTICE_OUTSIDE_NEW`, `TEXT_PLUGIN_READ_ONLY` ("Part of
  plugin `{id}`; change it through the plugin"), `TEXT_IMPORT_MISSING`, `TEXT_IMPORT_OUTSIDE`,
  `TEXT_IMPORT_REPEAT`, `TEXT_OTHER_READ_ONLY`, `TEXT_OTHER_UNDOCUMENTED`, `TEXT_OTHER_UNKNOWN`
  ("Peroun does not know this agent's files yet"), `TEXT_NOT_TEXT`, `TEXT_KEY_NOT_STORED`,
  `TEXT_KEY_IN_BOTH`, `TEXT_KEY_WARNING`, `TEXT_NO_SAMPLE`, `TEXT_SAMPLE_PATTERN`,
  `TEXT_SAMPLE_TOO_LARGE`, `TEXT_SHELL_REFUSED` ("This system's agent does not run this hook's
  `shell`", no name, as the rule answers `&'static str`), `TEXT_IMPORT_BUDGET`,
  `TEXT_KEY_BACKUPS_LEFT`, `TEXT_KEY_PROFILE_LEFT` ("The key could not be stored in the system
  keychain, and the new profile `{name}` could not be removed; delete it in Connection profiles"),
  each with the spec's wording; `TEXT_NO_WINDOWS_RUN` moves from
  `types.rs` to lane B's `run.rs` (same text, `pub`; `config_run.rs`'s Windows test imports it
  from there), where lane B removes it; `KeyStore`, `NoKeys`
  (every call answers `Err("Not available")`), and `ProfileKeys` (over one `&ProfileStore`:
  `save_key` calls `ProfileStore::save(profile, Some(secret))`, `read_key` the new
  `ProfileStore::read_secret(id)`, the same keychain handle the save wrote through, `forget`
  `ProfileStore::delete(id)`), the one the app passes, built from the app's managed
  `ProfileStore`; `ConfigDeps.keys`; `OverviewDeps.rulings` (`Some(&state.rulings)` in
  `with_overview`, `None` in `config_stamps` and in Plan 8's tests);
  `ConfigState.rulings` (`rulings::Rulings::default()`), `ConfigState.watch`
  (`watch::Watch::new()`), `ConfigState.other_ids` (`others::OtherIds::default()`) and
  `ConfigState.plugin_files` (`plugin_items::PluginFiles::default()`: the `plg-<n>` ids lane C
  issues, each naming a canonical file and its plugin id).
- **Id namespaces.** Plan 8's `ConfigIds` (`cfg-<n>`) never holds a path under
  `<config>/plugins/` or an unrouted import; the ids Plan 8's overview issues for a link-out
  item's canonical target and for managed items stay, and `check_target` refuses their writes as in
  Plan 8. A
  plugin item, a plugin's hooks file and an import with no `config_route` entry never get a
  `cfg-` id: plugin files get `plg-<n>` from `PluginFiles` (at most `MAX_CONFIG_IDS`, oldest
  dropped first), their hook rows `plg-<n>/<hook key>`, and an unrouted import `imp-<n>`, numbered
  by each overview and stored nowhere; other agents' files keep `oth-<n>`. Every id-based path of
  Plan 8 and Plan 8b (`entry_of` in `files.rs`, `hooks::split`, `move_key_with`) resolves
  through `ConfigIds` only, so `config_delete`, `config_restore`, `config_backups`,
  `config_forget_backups`, the hook edits, switches, sample and run, and `config_move_key` answer
  their unknown-item line (`GONE` or `TEXT_HOOK_CHANGED`) for any other id, before touching a file
  (the form previews name a level, not an id). Only `config_open` (`open_with`, lane C) resolves
  `plg-` ids, read-only, and answers
  `TEXT_IMPORT_OUTSIDE` for an `imp-` id.
- **`profiles.rs`.** `ProfileStore::read_secret(&self, id) -> Result<Option<String>, String>`
  answers `self.secrets.get(id)` for a profile key id (`is_profile_key_id`), else an error; it is
  `pub(crate)`, never an IPC command, and its value is never logged.
- **`backups.rs`.** `Backups::replace(&self, path, id, bytes) -> io::Result<()>` writes `bytes` in
  place of the backup `id` of `path` (the same id check as `read`, written to a new file in the
  same folder and renamed over it, folder permissions kept), so lane D can take a moved key out of
  the backups.
- **`extensions`.** `ExtState::plugin_list_now(&self, cwd: &Path, folder: Option<&Path>) ->
  Result<PluginList, JobError>` calls `ExtensionsCore`'s new `plugin_list_now`, which runs Plan 3's
  `plugins::list(&self.ctx, false, cwd, folder)` on the calling thread (the config commands already
  run on a blocking thread): the same runner, flag, timeout, `keep_folder` and redaction as the
  Plugins view's listing, without the job queue's event. It takes no scheduler slot: Plan 3's
  scheduler keeps writes in one pool and reads in another and never holds a read back while a
  write runs, so the Plugins view's own listing can already meet an install or a removal; a
  listing that does answers what the tool prints or its error, shown as the status line, and the
  next open, folder change or Refresh reads again.
- **Moves and wiring, real.** `config/diff.rs` takes `line_diff`, `hunks_of`, `shown_line`,
  `CONTEXT` and `MAX_DIFF_CELLS` from `write.rs` unchanged, and `write.rs` calls it; Plan 8's diff
  tests stay green. `previews::Then` gains `MoveKey { name: String, profile: Profile }`.
  `confirm::run_text(command, shell)` adds the line "Shell: `<shell>`" after the question's empty
  line, before the command, with hidden and control characters shown as codes as the command's
  are; `Consent::confirm_run` gains the argument `shell`, which `NativeConsent` passes to
  `run_text`. `hook_run_with` fills it with `Shell.program`'s full path (so a
  `CLAUDE_CODE_GIT_BASH_PATH` naming an unexpected file shows whole) and answers
  `HookRun.shell = Shell.label`, the short name (`Shell` gains `label`; on Unix `/bin/sh` for
  both); the five fake `Consent`s under `app/src-tauri/tests/` take the new argument and ignore it.
  The overview's `runnable` and `hook_run_with` call `hook.run_refusal()` (the crate's) and the
  host's `run_refusal` and its `TEXT_RUN_SHELL` are removed. `overview_with`, when
  `deps.rulings` is `Some(r)`, calls `rulings::record(r, folder, &ruled)` just before it answers,
  `ruled` holding, for each level it marked read-only with `TEXT_OTHER_CONFIG_DIR` (`User`) or
  `TEXT_SAME_FILE` (`Project`), that level's canonical settings file, the level and the line.
  Every write path (`preview_with`, `preview_then_with`, `save_with`, `check_with`,
  `editor_save_config_with`, `new_with`, `delete_with`, `restore_with`, the host hook edits) calls
  `rulings::refusal(rulings, path, level)` first, with the canonical target path and the level of
  its `ConfigTarget` or `ConfigEntry`, and answers its line.
- **`save_with` for a `Then::MoveKey` preview**, in exactly this order, every other save as in
  Plan 8:
  1. the hash check (a changed file answers `Conflict`; the keychain is untouched);
  2. `gate` (`Invalid` answered; `Cancelled` puts the review back; the keychain is untouched);
  3. `off.fits` (a `RecordOff` only, so never for a key move);
  4. `move_key::before_write(deps, &held, old.as_deref())`, `old` the bytes the hash check read;
     its `Err` is answered and nothing is written;
  5. `backups.before`; its failure answers `Err(move_key::after_write_failed(deps, &held,
     NOT_SAVED))`;
  6. `write_held`; `Err(e)` answers `Err(after_write_failed(deps, &held, e))` and `Ok(false)` (a
     conflict at the write) `Err(after_write_failed(deps, &held, NOT_SAVED))`;
  7. on success `move_key::after_write(deps, &held)`, whose `Option<String>` becomes the answer's
     new `ConfigSaved::Saved { item_id, warning }` field (`None` on every other save).
- Every write calls `deps.state.watch.wrote(path)` after it lands. The app's setup calls
  `watch::start(app)`, a stub that does nothing.
- **Rulings before writes and in the editor.** `config/mod.rs` gains `pub(crate) fn
  ensure_rulings(app, path: Option<&Path>)`: when `path` is given and `config_route` names no
  config root for it, it does nothing; otherwise it calls `rulings::ensure_with(&state.rulings,
  &roots, &scratch, &|cwd| provenance::resolve(app, cwd))`, with the overview's "Everywhere"
  scratch folder. `config_open`, Plan 8's write commands (`config_preview`, `config_save`,
  `config_check`, `config_new`, `config_delete`, `config_restore`, `config_hook_edit`,
  `config_hook_remove`, `config_hook_set_on`) and the new ones below that say so call
  `ensure_rulings(app, None)` before `with_deps`; `editor/save.rs`'s `editor_open` and `editor_save`
  call it with the id's
  canonical path, so an ordinary file never waits for the provenance. `editor_open_routed` gains
  `refused: &dyn Fn(&Path) -> Option<String>`, asked with the canonical path before the route's
  rule: its line, when `Some`, is the open's read-only reason, and for a `Config`-origin grant
  that `config_route` does not name it replaces `CANNOT_SAVE`. `editor_open` passes
  `|p| config_route(p, &roots, known).and_then(Result::ok).and_then(|e|
  rulings::refusal(&state.rulings, p, e.level)).map(str::to_string).or_else(||
  plugin_items::read_only_line(&state.plugin_files, p))`: the level is the route entry's, and a
  path with no route has no ruling. `editor_save_routed` needs no change:
  its config branch is `editor_save_config_with`, which asks `refusal`.
- **Commands.** `config/mod.rs` registers the spec's eight new commands; `lib.rs` lists them. Each
  body is exactly this (stubs answer `NOT_AVAILABLE`, `config_deleted` and
  `config_sample_sessions` an empty list):
  - `config_plugin_items(folder)`: `with_overview`, then `plugin_items_with(d, &state.plugin_files,
    &list, folder)` with `list = |cwd| ext.plugin_list_now(cwd, filter).map_err(|e| e.message)`
    where `ext` is the managed `ExtState` and `filter` is the folder's canonical path (`None` for
    "Everywhere"); Plan 3's messages are already redacted (`first_stderr_line`), and
    `plugin_items_with` cleans the line again. Folder and scratch as the overview's.
  - `config_deleted()`: `ensure_rulings(app, None)`, `with_deps`, `deleted_with(d)`.
  - `config_restore_deleted(deletedId, backupId)`: `ensure_rulings`, `with_deps`,
    `restore_deleted_with`.
  - `config_sample_sessions(hookId)`: `with_deps`, `sample_sessions_with(d, &hook_id)`.
  - `config_hook_session_sample(hookId, sessionKey)`: `with_deps`, `session_sample_with(d,
    &history, ...)` with `history = |key| agent.history(key)` over the managed `AgentState`
    (`AgentState::history`, which is `AgentHost::history`).
  - `config_move_key(itemId, name, profileName)`: `ensure_rulings`, `with_deps`, `move_key_with`.
  - `config_other_agents(folder)`: `with_overview`, then `other_agents_with(d,
    &state.other_ids, &others::system_root(d.env), &installed, folder)` with `installed =
    |id|` true when that id's
    `AgentInfo` in `agents::settings::agents_infos(agents_state, &login_path(false), pathext())`,
    read once per call, has `found` or `chosen` set (Plan 6's own finder:
    `peroun_agents::table::find` with `AGENT_PATHEXT`, never the environment's `PATHEXT`).
    `agents_infos` is new in `agents/settings.rs`, `pub(crate)`: `infos(&lock(&state.settings),
    path, pathext)`, the list `agents_list` answers without taking its one-time notice, so the
    "settings were reset" line still reaches Plan 6's Settings view.
  - `config_other_text(itemId)`: `other_text_with(&state.other_ids, &item_id)`; no deps.
  `with_deps` builds `keys` as `ProfileKeys { profiles: &store }` from the managed
  `ProfileStore`, or `&NoKeys` when it is absent.
- **Host stubs.** Until their lane: `rulings::refusal` `None`, `record` and `ensure_with` nothing;
  `deleted_with` an empty list, `restore_deleted_with` `NOT_AVAILABLE`; `hook_shell` on Unix
  `/bin/sh -c` (label `/bin/sh`) for `Default` and `Bash` and `TEXT_SHELL_REFUSED` for
  `PowerShell`, so a `"powershell"` hook that lane A's rule lets through never runs through
  `/bin/sh` before lane B lands, and on Windows `TEXT_NO_WINDOWS_RUN` for every kind;
  `sample_sessions_with` none,
  `session_sample_with` `NOT_AVAILABLE`; `plugin_items_with` no rows, `read_only_line` `None`;
  `move_key_with` `NOT_AVAILABLE`, `before_write` `Ok(())`, `after_write_failed` its `err`,
  `after_write` `None`; `Watch::poll_with` and `wrote` nothing; `other_agents_with` no agents,
  `other_text_with` `NOT_AVAILABLE`.
- **UI.** `app/ui/src/api.ts` holds the new shared types and fields beside Plan 8's, and
  `config/types.ts` re-exports them; `config/limits.ts` the UI rows; `configApi.ts` one wrapper per
  new command (`configPluginItems`, `configDeleted`, `configRestoreDeleted`, `configSampleSessions`,
  `configSessionSample`, `configMoveKey`, `configOtherAgents`, `configOtherText`), each `invoke` of
  its command with its arguments in camel case; `ConfigView.tsx` gains the tab "Other agents"
  rendering `OtherAgentsTabSlot`, which loads `OtherAgentsTab` through `lazy`.

## Interfaces

Each consuming task copies its part verbatim. Plan 8's signatures (P8-T02) hold unchanged except
`ConfigDeps`, `OverviewDeps` and `Shell` (one field each), `run_text`, `Consent::confirm_run`
and `editor_open_routed` (one argument each), `ConfigSaved::Saved` (one field, `warning`), and
`Backups` and `ProfileStore` (one method each).

```rust
// peroun-config
pub enum ItemKind { Settings, Instructions, Memory, Agent, Command, Skill, OutputStyle,
    SkillFile, Keybindings }                                                      // lib.rs
pub enum Category { Instructions, Memory, Permissions, Environment, Model, StatusLine,
    OutputStyle, Hooks, Agents, Commands, Skills, OutputStyles, Other, Keybindings } // applies.rs
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HookShell { Default, Bash, PowerShell }                                  // hooks.rs
impl Hook { pub fn run_shell(&self) -> Result<HookShell, &'static str>;
    pub fn run_refusal(&self) -> Option<&'static str>; pub fn runnable(&self) -> bool; }
pub struct PluginRoot { pub id: String, pub level: Level, pub folder: PathBuf }   // plugins.rs
pub struct PluginScan { pub items: Vec<Found>, pub hooks: Vec<Hook>, pub problems: Vec<String>,
    pub truncated: usize }
pub fn scan_plugin(root: &PluginRoot) -> PluginScan;
pub struct SkillFile { pub name: String, pub path: PathBuf, pub outside: bool }  // scan.rs
pub fn skill_files(skill_dir: &Path, root: &Path) -> (Vec<SkillFile>, usize);   // (files, cut)
pub fn walk_paths(roots: &Roots, shared: bool, limit: usize)  // real; shared: managed and user
    -> Vec<(PathBuf, Level, ItemKind, std::fs::Metadata)>;    // too; at most `limit` files
pub struct Import { pub spec: String, pub path: PathBuf, pub from: PathBuf, pub depth: usize,
    pub found: bool, pub repeat: bool, pub skipped: bool }                       // imports.rs
pub enum ImportRead { Text(String), Missing, Skipped }  // Skipped: not read, not even checked
pub fn import_specs(text: &str) -> Vec<String>;
pub fn follow(file: &Path, home: &Path, read: &dyn Fn(&Path) -> ImportRead) -> Vec<Import>;
pub enum OtherLevel { System, User, Project }                                     // others.rs
pub enum Notation { Json, Jsonc, Toml, Markdown }
pub enum Base { Home(&'static str), Var { name: &'static str, home: &'static str },
    Project(&'static str), System(&'static str),
    VarOrSystem { name: &'static str, system: &'static str } }  // the path below its base
pub struct OtherSpec { pub agent: &'static str, pub level: OtherLevel, pub base: Base,
    pub pattern: &'static str, pub notation: Notation }  // pattern: a file name or `dir/**/*.ext`
pub const AGENT_FILES: &[OtherSpec];
pub struct OtherFound { pub agent: &'static str, pub level: OtherLevel, pub label: String,
    pub path: PathBuf, pub notation: Notation, pub exists: bool, pub bytes: Option<u64> }
pub fn other_files(env: &peroun_paths::Env, system: &Path, project: Option<&Path>)
    -> Vec<OtherFound>;                                   // system: the system root, injected
pub fn system_root(env: &peroun_paths::Env) -> PathBuf;
pub fn masked_lines(text: &str, notation: Notation) -> (String, usize);           // (text, masked)
pub struct FileStamp { pub path: PathBuf, pub level: Level, pub kind: ItemKind, pub bytes: u64,
    pub modified_ms: u64 }                                                        // stamps.rs
pub fn stamps(roots: &Roots, folders: &[PathBuf]) -> Vec<FileStamp>;

// peroun-cli
pub struct Plugin { /* Plan 3's fields */ pub install_path: Option<String> }

// the host: config/types.rs
pub trait KeyStore: Send + Sync {
    fn save_key(&self, profile: Profile, secret: &str) -> Result<(), String>;
    fn read_key(&self, profile_id: &str) -> Result<Option<String>, String>;
    fn forget(&self, profile_id: &str) -> Result<(), String>; }
pub struct NoKeys;
pub struct ProfileKeys<'a> { pub profiles: &'a ProfileStore }
impl ProfileStore { pub(crate) fn read_secret(&self, id: &str)
    -> Result<Option<String>, String>; }                                // profiles.rs
impl Backups { pub fn replace(&self, path: &Path, id: &str, bytes: &[u8])
    -> io::Result<()>; }                                                  // config/backups.rs
pub struct ConfigDeps<'a> { pub env: &'a Env, pub known: &'a [PathBuf],
    pub state: &'a ConfigState, pub viewer: &'a ViewerState, pub consent: &'a dyn Consent,
    pub live: &'a [LiveSession], pub announce: &'a dyn Fn(&Written), pub now_ms: u64,
    pub keys: &'a dyn KeyStore }
pub struct OverviewDeps<'a> { pub env: &'a Env, pub known: &'a [PathBuf],
    pub ids: &'a ids::ConfigIds, pub off: &'a off::OffRecords, pub live: &'a [LiveSession],
    pub profiles: &'a [(String, String)], pub scratch: &'a Path,
    pub provenance: &'a dyn Fn(&Path) -> Result<ConfigProvenance, String>,
    pub rulings: Option<&'a rulings::Rulings> }                       // config/overview.rs
pub struct ConfigState { /* Plan 8's fields */ pub rulings: rulings::Rulings,
    pub watch: watch::Watch, pub other_ids: others::OtherIds,
    pub plugin_files: plugin_items::PluginFiles }
// config/mod.rs
pub(crate) fn ensure_rulings(app: &AppHandle, path: Option<&Path>);
// editor/save.rs
pub fn editor_open_routed(viewer: &ViewerState, id: &str, known: &[PathBuf], roots: &Roots,
    refused: &dyn Fn(&Path) -> Option<String>) -> Result<EditorText, String>;
// agents/settings.rs
pub(crate) fn agents_infos(state: &AgentsState, path: &OsStr, pathext: Option<&OsStr>)
    -> Vec<AgentInfo>;                                       // agents_list's list, notice kept
// extensions/commands.rs
impl ExtState { pub(crate) fn plugin_list_now(&self, cwd: &Path, folder: Option<&Path>)
    -> Result<PluginList, JobError>; }
// config/previews.rs
pub enum Then { RecordOff(OffRecord), DropOff(String), MoveKey { name: String, profile: Profile } }
pub trait Consent: Send + Sync {
    fn confirm_code(&self, changes: &[CodeChange]) -> bool;
    fn confirm_secret(&self, names: &[String]) -> bool;
    fn confirm_run(&self, command: &str, shell: &str) -> bool; }       // config/types.rs
// config/confirm.rs
pub fn run_text(command: &str, shell: &str) -> String;
// config/run.rs (lane B)
pub struct Shell { pub program: PathBuf, pub args: Vec<String>, pub label: String }
pub fn hook_shell(env: &Env, kind: HookShell) -> Result<Shell, &'static str>;
// config/diff.rs (lane A)
pub fn line_diff(old: &str, new: &str) -> Option<Vec<Hunk>>;
pub fn function_context(old_lines: &[&str], first: usize) -> Option<String>;
// config/rulings.rs (lane A)
#[derive(Default)]
pub struct Rulings { /* (canonical settings file, level) → line, for the app run */ }
pub fn record(rulings: &Rulings, folder: Option<&Path>,
    ruled: &[(PathBuf, Level, &'static str)]);
pub fn ensure_with(rulings: &Rulings, roots: &Roots, scratch: &Path,
    provenance: &dyn Fn(&Path) -> Result<ConfigProvenance, String>);
pub fn refusal(rulings: &Rulings, path: &Path, level: Level) -> Option<&'static str>;
// config/deleted.rs (lane A)
pub fn deleted_with(deps: &ConfigDeps<'_>) -> Result<Vec<DeletedFile>, String>;
pub fn restore_deleted_with(deps: &ConfigDeps<'_>, deleted_id: &str, backup_id: &str)
    -> Result<Preview, String>;
// config/samples.rs (lane B)
pub fn sample_sessions_with(deps: &ConfigDeps<'_>, hook_id: &str)
    -> Result<Vec<SampleSession>, String>;
pub fn session_sample_with(deps: &ConfigDeps<'_>,
    history: &dyn Fn(&str) -> Result<Vec<Value>, String>, hook_id: &str, session_key: &str)
    -> Result<SessionSample, String>;
// config/plugin_items.rs (lane C)
pub fn roots_of(list: &PluginList, folder: Option<&Path>, config: &Path)
    -> (Vec<PluginRoot>, usize);                                  // (loaded, outside the folder)
pub fn plugin_items_with(deps: &OverviewDeps<'_>, files: &PluginFiles,
    list: &dyn Fn(&Path) -> Result<PluginList, String>, folder: Option<&str>)
    -> Result<PluginItems, String>;
#[derive(Default)]
pub struct PluginFiles { /* plg-<n> → canonical file and plugin id, for the app run */ }
pub fn read_only_line(files: &PluginFiles, path: &Path) -> Option<String>; // TEXT_PLUGIN_READ_ONLY
// config/move_key.rs (lane D)
pub fn move_key_with(deps: &ConfigDeps<'_>, item_id: &str, name: &str, profile_name: &str)
    -> Result<Preview, String>;
pub fn before_write(deps: &ConfigDeps<'_>, held: &Held, old: Option<&[u8]>)
    -> Result<(), String>;                                 // old: the bytes the hash check read
pub fn after_write_failed(deps: &ConfigDeps<'_>, held: &Held, err: String) -> String;
pub fn after_write(deps: &ConfigDeps<'_>, held: &Held) -> Option<String>;   // a warning, if any
// config/watch.rs (lane D)
pub struct Watch { /* baselines, settling counts */ }
impl Watch { pub fn new() -> Watch; pub fn wrote(&self, path: &Path);
    pub fn poll_with(&self, env: &Env, known: &[PathBuf], live: &[LiveSession],
        post: &dyn Fn(&str, &str)); }                            // post(session key, line)
pub fn start(app: &AppHandle);
// config/others.rs (lane E)
#[derive(Default)]
pub struct OtherIds { /* oth-<n> → path and notation, for the app run */ }
pub fn other_agents_with(deps: &OverviewDeps<'_>, ids: &OtherIds, system: &Path,
    installed: &dyn Fn(&str) -> bool, folder: Option<&str>) -> Result<OtherAgents, String>;
pub fn other_text_with(ids: &OtherIds, item_id: &str) -> Result<OtherText, String>;
```

```ts
// app/ui/src/config/configApi.ts
export const configPluginItems = (folder: string | null) => invoke<PluginItems>(…);
export const configDeleted = () => invoke<DeletedFile[]>(…);
export const configRestoreDeleted = (deletedId: string, backupId: string) => invoke<Preview>(…);
export const configSampleSessions = (hookId: string) => invoke<SampleSession[]>(…);
export const configSessionSample = (hookId: string, sessionKey: string) =>
  invoke<SessionSample>(…);
export const configMoveKey = (itemId: string, name: string, profileName: string) =>
  invoke<Preview>(…);
export const configOtherAgents = (folder: string | null) => invoke<OtherAgents>(…);
export const configOtherText = (itemId: string) => invoke<OtherText>(…);
// app/ui/src/config/OtherAgentsTabSlot.tsx
export function OtherAgentsTabSlot(props: { folder: string | null }): JSX.Element;
```

## Tests

- `config_limits_match_the_spec` (`crates/peroun-config/tests/limits_8b.rs`, and the host's in
  `app/src-tauri/tests/config_types_8b.rs`): every new row of the spec's Limits table, by name and
  value.
- `ui_limits_match_the_core` (`app/ui/tests/interfaces-8b/limits.test.ts`): the UI rows equal the
  core's.
- `named_lists_hold_the_ruled_entries`: `SECRET_ONLY_FILES` and `MOVABLE_KEYS` hold the spec's
  entries after P8-S2's rulings.
- `new_config_types_serialise_in_camel_case`: each new type and field, `ItemKind`'s two kinds as
  `skillFile` and `keybindings`, `HookRun.shell`, `ConfigSaved::Saved.warning`.
- `item_kinds_cover_skill_files_and_keybindings`: `applies` of `Category::Keybindings` is E9's;
  Plan 8's `changed` never answers it.
- `new_commands_are_registered` (`app/src-tauri/tests/config_commands_8b.rs`): each of the eight
  names is in the invoke handler and answers its stub.
- `config_deps_carry_a_key_store` and `key_store_round_trips_through_profiles`
  (`app/src-tauri/tests/config_keys.rs`): one `ProfileStore` over a temporary profiles file and a
  `peroun_secrets::MemoryStore`, wrapped in `ProfileKeys`, saves a profile with its key and
  `read_key` answers the same value from that store, and `forget` removes the profile and its key
  (`list` no longer has it, `read_secret` answers `None`); `read_secret` of a non-profile id is an
  error; `NoKeys` refuses all three.
- `backups_replace_in_place` (`config_keys.rs`): `replace` of a listed backup changes its bytes
  and keeps its id and the list's order; an unknown or malformed id is `NotFound` and writes
  nothing.
- `plugin_list_carries_install_path` (`crates/peroun-cli/tests/plugin_install_path.rs`): the C1
  fixture's rows carry it, the built-in row does not, a path with a control character is `None`,
  `serde_json::to_value` of a row has no `installPath`, and `Debug` prints its length only.
- `walk_paths_is_the_stamps_walk` (`crates/peroun-config/tests/walk_paths.rs`): over a synthetic
  tree with every Plan 8 kind at both levels, the paths equal the scan's item paths and fixed-name
  files, at their levels and kinds; no file is opened (a file without read permission on Unix is
  still listed); with `shared` false the same tree with a project lists only its project and
  local paths, no managed or user one (`limit` `usize::MAX` in each).
- `walk_paths_stops_at_the_limit` (`walk_paths.rs`): over the same tree, `limit` N answers the
  first N of the unlimited walk's files in the same order, and `limit` 0 none; a tree whose first
  level holds more than N files answers no file of a later level.
- `run_text_names_the_shell`: the line sits after the question's empty line, shows a full path
  with a hidden character as a code, and the cap counts it.
- `config_wiring_8b.rs`, over Plan 8's test rig with a fake `Consent`, `KeyStore` and closures:
  `move_key_hooks_wrap_the_write` (with the stubs, a `Then::MoveKey` preview made through
  `preview_then_with` saves and removes the entry; a write made to fail, and a `backups.before`
  made to fail (the backups folder read-only on Unix), each answer `Err` with what the stub
  `after_write_failed` passes through (the write's error, `NOT_SAVED`) and leave the file
  unchanged; lane D's tests cover the hooks' bodies and the conflict at `write_held`);
  `config_ids_never_name_plugin_files_or_unrouted_imports` (an overview, with stub lanes, issues
  no `cfg-` id for a path under `<config>/plugins/` or for an import with no route; the `cfg-` ids
  it issues for a link-out item's canonical target and for managed items, as Plan 8 does, are
  refused by `check_target` as before; and `delete_with`, `backups_with`, `restore_with`,
  `forget_backups_with`, `hook_remove_with` and `hook_set_on_with` of `plg-1`, `plg-1/k` and
  `imp-1` answer their unknown-item line);
  `overview_records_rulings_when_given` (with the stub `record`, an overview with `rulings:
  Some(&r)` compiles and answers as with `None`; lane A's tests cover the record's body);
  `editor_open_takes_the_refused_line` (a `refused` line makes a config file read-only with that
  line, and a `Config` grant with no route shows it in place of `CANNOT_SAVE`);
  `run_confirmation_gets_the_full_path` (the fake `Consent` receives `Shell.program` and
  `HookRun.shell` is the label).
- `new_config_wrappers_invoke_their_commands`, `initial_code_calls_no_new_config_wrapper`,
  `other_agents_tab_slot_is_lazy` (`app/ui/tests/interfaces-8b/`).
- `config_tests_use_their_own_env` (extended): fails when a new test path reads any of the other
  agents' variables from the process; `tests_run_with_their_own_home` (extended): the five names
  point into the test home.
- Per-lane stub tests, deleted by each lane's first test author: `lane_a_stubs`
  (`config_stubs_8b_a.rs`, `smoke_8b_a.rs`), `lane_b_stubs`, `lane_c_stubs`, `lane_d_stubs`,
  `lane_e_stubs`, each asserting its lane's stubs answer as Behaviour says.
- Plan 8's tests stay green, the moved diff's included.

## Steps

- [ ] Test author (blind, sparse tree): the frozen tests and the stub tests, from this file, the
  spec and P8-S2's fixtures.
- [ ] Implement: the types, constants, lines, stubs, moves, wiring, commands, slot and budget;
  `cargo xtask check`; the first chunk measured against the cap: 0.14.0's first chunk (the
  orchestrator's measure before this task, as P8-S2 measured 0.11.0) plus 128 B.
- [ ] Commits `test(P8-T14): …` and `feat(P8-T14): …`; review; set this task `done`.
