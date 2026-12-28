---
id: P8-T19
title: "Plugin items"
plan: plan-8b-agent-configuration-follow-up
status: done
depends_on: [P8-T14]
test_commit: fc184b8a4b5fd77e334ac4d6f01446000ee296d0
feat_commit: d8f93f0eeaf39f56824032de2fdc62a590e88293
---

# P8-T19: Plugin items

Lane C, first. Plan: `docs/plans/plan-8b-agent-configuration-follow-up.md`; spec Section 1 and the
Plugins table as P8-S2's E3 ruled it. The agents, commands, skills and hooks of every plugin the
agent loads for a folder, read-only, beside the levels' items.

## Files

- Modify: `crates/peroun-config/src/plugins.rs`, `app/src-tauri/src/config/plugin_items.rs`,
  `app/src-tauri/src/config/files.rs` (`open_with` answers a plugin item read-only)
- Tests: new `crates/peroun-config/tests/plugins.rs`, `app/src-tauri/tests/config_plugin_items.rs`
  (both read `fixtures/config/plugins/`). The test author deletes lane C's stub tests,
  `crates/peroun-config/tests/smoke_8b_c.rs` and `app/src-tauri/tests/config_stubs_8b_c.rs`, in the
  `test(P8-T19)` commit
- Changelog: `changelog.d/config-plugin-items.added.md` ("The configuration view lists the agents,
  commands, skills and hooks your plugins bring.")

## Behaviour

- **`scan_plugin(root)`.** `root.folder` is the plugin's canonical folder. The manifest
  `.claude-plugin/plugin.json` is read up to `MAX_SETTINGS_BYTES` and parsed with Plan 8's parser; a
  file that does not parse is a problem and the defaults apply. For each of `agents`, `commands` and
  `skills`, a string or a list of strings names paths relative to the folder; a path that is
  absolute, holds `..` past the folder, or resolves (links followed) outside it is a problem
  ("`commands` names a path outside the plugin; not read") and is skipped; without the member, the
  default folder (`agents/`, `commands/`, `skills/`) is read. Each folder is scanned with Plan 8's
  rules for its kind (names, namespaces, descriptions cleaned and cut, `MAX_ITEMS_PER_KIND`,
  `MAX_SCAN_ENTRIES`, `MAX_LIST_DEPTH`, links out of the plugin folder marked `outside`, front
  matter problems), each `Found` at `root.level`. A folder with no manifest is read by its
  default folders. Hooks (P8-S2's E3): `hooks/hooks.json` always, and the manifest's `hooks` as
  well: an object is the event map itself (`{ "<Event>": [ … ] }`; a member `hooks` inside it is
  not an event and adds nothing); a string names a JSON file inside the folder (the path rule
  above); each file's top `hooks` member, and the inline object, go through Plan 8's
  `hooks_of(root.level, None, &json!({"hooks": …}))`, the file's hooks first. `truncated` counts
  items left out by the caps.
- **`roots_of(list, folder, config)`.** Keeps installed rows with `enabled: true` (which the
  listing already answers for its `cwd`, P8-S2's E3), an
  `install_path`, and a scope that reaches the folder (user and managed always; project and local
  when `project_path`, canonical, equals the folder; for "Everywhere" (`None`) user and managed
  only), whose canonical `install_path` lies inside `<config>/plugins/`; a row outside counts in the
  second number. Each becomes a `PluginRoot` with its id, the level of its scope and the folder; at
  most `MAX_PLUGINS`, in the listing's order.
- **`plugin_items_with(deps, files, list, folder)`.** Checks `folder` as the overview does
  (`check_known`), calls `list(cwd)` (the folder's canonical path, or the "Everywhere" scratch
  folder; the command's closure already drops other folders' project and local rows through Plan 3's
  `keep_folder`, and `roots_of` checks the folder again), applies `roots_of` and `scan_plugin`,
  issues each item's canonical file, and each plugin's hooks file, a `plg-<n>` id from `files` with
  its plugin id (the id already issued for that file, or a new one; at most `MAX_CONFIG_IDS`, oldest
  dropped first; never an id from `deps.ids`, whose `ConfigIds` holds only routed files), and
  answers `PluginItems`: one `ConfigItem` per item with its `plg-` id, its level the plugin's,
  `plugin` the plugin's id, `readOnly` `TEXT_PLUGIN_READ_ONLY` with the id, `shadowedBy` `None`, and
  `name` `<plugin name>:<name>` for agents, commands and skills alike, a command's subfolders joined
  by `:` as in Plan 8 (`<plugin name>:nested:x`), as P8-S2's E3 found the agent offers them (the
  plugin name the part of the id before `@`); one `HookRow` per hook with `plugin`, the id `<hooks
  file's plg- id>/<hook key>`, which Plan 8's `hooks::split` never resolves (it asks `ConfigIds`),
  `editable` and `runnable` false, its command masked by `mask_words` and `commandHidden` as Plan 8
  sets it; `status` one line when anything was left out ("2 plugin folders outside the agent's
  folders were not read", "and N more plugins", the scan's problems joined), or the listing's error
  redacted as Plan 3's errors are ("Plugin items could not be read: …").
- **Opening.** `open_with` of a `plg-` id resolves it through `deps.state.plugin_files` (an id it
  does not hold answers Plan 8's `GONE`), checks the file is still inside `<config>/plugins/`, and
  grants it with the `Config` origin; `cfg-` ids open as in Plan 8. `read_only_line(files, path)`
  answers `TEXT_PLUGIN_READ_ONLY` with the plugin's id for a file `files` holds, else `None`;
  P8-T14's `editor_open` passes it through `refused`, so the editor opens the file read-only with
  that line in place of `CANNOT_SAVE`.
- **Never written.** A `plg-` id is in no `ConfigIds`, so every id-based write path of Plan 8 and
  Plan 8b (`entry_of`, `hooks::split`, `move_key_with`) answers its unknown-item line before it
  reads a file; `config_route` never names a file under `<config>/plugins/` (Plan 8), so an editor
  save of a plugin file is refused too (P8-T14).
- **Order.** Plugin rows follow the levels' rows of their group, never shadow a level's item and
  are never shadowed, as E3 recorded the agent offers both (a level's item `x` and a plugin's
  `<plugin>:x` are both listed).
- **The command** `config_plugin_items` (P8-T14, frozen `config/mod.rs`) passes `list = |cwd|
  ext.plugin_list_now(cwd, filter).map_err(|e| e.message)`: Plan 3's `plugins::list(ctx, false,
  cwd, filter)` on the calling thread, `filter` the folder's canonical path or `None`, the error's
  message already redacted by Plan 3 and cleaned again here.

## Interfaces

Copied verbatim from P8-T14 and Plan 8:

```rust
pub struct PluginRoot { pub id: String, pub level: Level, pub folder: PathBuf }   // peroun_config
pub struct PluginScan { pub items: Vec<Found>, pub hooks: Vec<Hook>, pub problems: Vec<String>,
    pub truncated: usize }
pub fn scan_plugin(root: &PluginRoot) -> PluginScan;
pub fn hooks_of(level: Level, folder: Option<&Path>, value: &Value) -> Vec<Hook>;    // Plan 8
pub struct Found { pub level: Level, pub kind: ItemKind, pub name: String, pub path: PathBuf,
    pub description: Option<String>, pub problem: Option<String>, pub outside: bool } // Plan 8
pub fn mask_words(text: &str) -> String;                                           // Plan 8
pub struct Plugin { pub id: String, pub name: String, pub marketplace: String,
    pub version: Option<String>, pub scope: PluginScope, pub enabled: bool,
    pub description: Option<String>, pub errors: Vec<String>, pub update: Option<String>,
    pub project_path: Option<String>, pub install_path: Option<String> }  // peroun_cli
pub struct PluginList { pub installed: Vec<Plugin>, pub available: Vec<AvailablePlugin>,
    pub dropped: usize }                                                  // peroun_cli (Plan 3)
pub fn roots_of(list: &PluginList, folder: Option<&Path>, config: &Path)
    -> (Vec<PluginRoot>, usize);
pub fn plugin_items_with(deps: &OverviewDeps<'_>, files: &PluginFiles,
    list: &dyn Fn(&Path) -> Result<PluginList, String>, folder: Option<&str>)
    -> Result<PluginItems, String>;
#[derive(Default)]
pub struct PluginFiles { /* plg-<n> → canonical file and plugin id, for the app run */ }
pub fn read_only_line(files: &PluginFiles, path: &Path) -> Option<String>;
pub fn editor_open_routed(viewer: &ViewerState, id: &str, known: &[PathBuf], roots: &Roots,
    refused: &dyn Fn(&Path) -> Option<String>) -> Result<EditorText, String>;   // P8-T14
pub fn hook_run_with(deps: &ConfigDeps<'_>, temp: &Path, hook_id: &str, sample: &str)
    -> Result<Option<HookRun>, String>;                                          // Plan 8
pub struct PluginItems { pub items: Vec<ConfigItem>, pub hooks: Vec<HookRow>,
    pub status: Option<String> }                                          // config/types.rs
pub fn open_with(deps: &ConfigDeps<'_>, item_id: &str) -> Result<String, String>;  // Plan 8
pub struct OverviewDeps<'a> { pub env: &'a Env, pub known: &'a [PathBuf],
    pub ids: &'a ids::ConfigIds, pub off: &'a off::OffRecords, pub live: &'a [LiveSession],
    pub profiles: &'a [(String, String)], pub scratch: &'a Path,
    pub provenance: &'a dyn Fn(&Path) -> Result<ConfigProvenance, String>,
    pub rulings: Option<&'a rulings::Rulings> }                       // Plan 8, P8-T14
pub fn delete_with(deps: &ConfigDeps<'_>, item_id: &str) -> Result<Preview, String>; // Plan 8
pub fn backups_with(deps: &ConfigDeps<'_>, item_id: &str) -> Result<Vec<Backup>, String>;
pub fn restore_with(deps: &ConfigDeps<'_>, item_id: &str, backup_id: &str)
    -> Result<Preview, String>;
pub fn forget_backups_with(deps: &ConfigDeps<'_>, item_id: &str) -> Result<(), String>;
pub fn hook_remove_with(deps: &ConfigDeps<'_>, hook_id: &str) -> Result<Preview, String>;
pub fn hook_set_on_with(deps: &ConfigDeps<'_>, hook_id: &str, on: bool) -> Result<Preview, String>;
pub fn hook_edit_with(deps: &ConfigDeps<'_>, target: &ConfigTarget, hook: &HookInput,
    hook_id: Option<&str>) -> Result<Preview, String>;                 // Plan 8 (config/hooks.rs)
```

`ConfigItem` and `HookRow` are P8-T14's (Plan 8's fields with `plugin`, `parent`, `import_spec`).

## Tests

- `manifest_paths_and_default_folders` (`crates/peroun-config/tests/plugins.rs`): a plugin with no
  manifest members lists its default folders; one naming `"commands": ["extra/"]` lists only those
  commands; a list of two paths lists both.
- `paths_out_of_the_plugin_are_problems`: `"../x"`, an absolute path and a link leaving the folder
  are problems and not read.
- `plugin_hooks_from_file_and_inline`: `hooks/hooks.json`, a named file and an inline event map
  each give their hooks with events, matchers and commands; a manifest naming a file or an inline
  map adds to `hooks/hooks.json`, both listed (`fixtures/config/plugins/p-hookpath`); an inline
  object wrapped in `hooks` (`p-proj`) adds none; a hooks file that does not parse is a problem.
- `plugin_without_a_manifest_reads_its_folders`: `fixtures/config/plugins/p-noman` lists its
  command and hook.
- `plugin_caps_hold`: `MAX_ITEMS_PER_KIND` items list and one more is counted in `truncated`; a
  manifest of `MAX_SETTINGS_BYTES` parses and one byte more is a problem.
- `links_out_of_a_plugin_are_read_only`: a command file linking outside is listed `outside`.
- `loaded_plugins_by_scope_enabled_and_folder` (`app/src-tauri/tests/config_plugin_items.rs`): from
  E3's listing fixture with paths placed in a temporary config directory, a disabled row, a
  project row of another folder and a built-in row are left out; user and managed rows reach every
  folder and "Everywhere"; a local row reaches only its folder.
- `install_paths_outside_plugins_are_counted`: a row whose `install_path` is outside
  `<config>/plugins/` (or links out of it) is not read and is counted in the status line.
- `plugin_rows_are_read_only_with_their_id`: each item has `plugin`, `readOnly` naming it and no
  shadow; a level's item of the same name keeps its own `shadowedBy`.
- `plugin_hooks_are_masked_and_not_runnable`: a hook command with a made-up token shows `•••`;
  `editable` and `runnable` are false; its id starts with its plugin's item id.
- `plugins_are_capped`: `MAX_PLUGINS` and one more loaded rows list `MAX_PLUGINS` and say "and 1
  more plugins".
- `failed_listing_is_a_status_line`: a `list` that answers an error with a made-up token in it
  gives no rows and a status line with the token masked.
- `plugin_items_open_read_only`: `open_with` of a plugin item grants it; `editor_open_routed` with
  `refused` = `|p| read_only_line(&files, p)` opens it read-only with `TEXT_PLUGIN_READ_ONLY` and
  the plugin's id; `editor_save_routed` of that id is refused; no file changes.
- `plugin_hook_ids_do_not_run`: `hook_run_with` of a plugin hook's id answers Plan 8's unknown-hook
  line before any confirmation, and the fake `Consent` records no call.
- `plugin_item_ids_are_never_written`: for every `plg-` id the listing gave (items and the hooks
  file) `deps.state.ids.entry(id)` is `None`; `delete_with`, `backups_with`, `restore_with` and
  `forget_backups_with` answer `GONE`; `hook_remove_with`, `hook_set_on_with` (on and off) and
  `hook_edit_with` (with a valid edit) of each plugin hook row's id answer `TEXT_HOOK_CHANGED`; no
  file under the
  temporary `<config>/plugins/` and no backup changes, and the fake `Consent` records no call.
- `plugin_and_level_items_keep_the_agents_order`: a level's command `x` and a plugin's command
  `x` are both listed, the plugin's after, neither with `shadowedBy`, as E3 recorded.
- `command_names_carry_the_plugin`: an agent, a command and a skill `x` of plugin
  `demo-tools@demo-market` are named `demo-tools:x`, and a command in `commands/nested/`
  `demo-tools:nested:x`, as E3 recorded.
- Test support: the `test(P8-T19)` commit deletes `crates/peroun-config/tests/smoke_8b_c.rs` and
  `app/src-tauri/tests/config_stubs_8b_c.rs`.

## Steps

- [ ] Test author (blind): the tests above, from this file, the spec and the fixtures; delete lane
  C's stub tests in the same commit.
- [ ] Implement until green; `cargo xtask check`.
- [ ] Commits `test(P8-T19): …` and `feat(P8-T19): …`; review; set this task `done`.
