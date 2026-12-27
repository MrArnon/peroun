---
id: P8-T05
title: "Config write rule, files and backups"
plan: plan-8-agent-configuration
status: done
depends_on: [P8-T03]
test_commit: 161651764289abade59e1c2f995be87bac816d27
feat_commit: a736a7083fbf303c7c707c979e996f58ef875b0d
---

# P8-T05: Config write rule, files and backups

Lane B, branched from lane A's reviewed P8-T03 commit. Plan:
`docs/plans/plan-8-agent-configuration.md`; spec Sections 4, 7 and 8. Every config write goes
through this task's code: previews of the exact bytes, the roots, the checks again at the write,
the native confirmations, backups, new files and deletes, and the editor's saves of `Config` ids.

## Files

- Modify: `app/src-tauri/src/config/{write,previews,backups,consent,files}.rs` (the stubs' bodies;
  the commands `config_preview`, `config_save`, `config_open`, `config_check`, `config_new`,
  `config_delete`, `config_backups`, `config_restore`, `config_forget_backups` and
  `config_pick_folder` are P8-T02's frozen wrappers in `config/mod.rs`, which call these
  functions), the `create` function in `crates/peroun-edit/src/save.rs`,
  `docs/adr/<n>-agent-configuration-writes.md` (written; status "Accepted"). The editor's and
  viewer's routing (`editor_open_routed`, `editor_save_routed`, `text_allowed`) is P8-T02's and
  frozen; this task fills `config_route`, `text_refused` and `editor_save_config_with`, which it
  calls. `app/src-tauri/src/extensions/plugins.rs`: one call in `switch`, Plan 3's plugin switch
  asking the code confirmation before it turns a plugin on (spec Decision 56); the question
  itself, `ConsentRequest::TurnOnPlugin`, and the message builder `config/confirm.rs` are P8-T02's,
  frozen and real.
- Tests: new `app/src-tauri/tests/{config_write,config_backups,config_editor_paths}.rs`,
  `crates/peroun-edit/tests/create.rs`;
  every test makes its config directory, projects and backup folder under a temporary folder and
  passes a fake `Consent` that records what it was asked. The test author deletes lane B's stub
  tests, `crates/peroun-config/tests/smoke_b.rs` and `app/src-tauri/tests/config_stubs_b.rs`, in the
  `test(P8-T05)` commit (spec Decision 53). Plan 3's tests that turn a plugin on
  (`app/src-tauri/tests/{ext_plugins,ext_jobs,ext_folders,e2e_extensions}.rs`) are updated in the
  same commit for the new question, and the switch's own tests are added to `ext_plugins.rs`
- Changelog: `changelog.d/agent-configuration-backups.added.md` ("Peroun keeps the last ten
  versions of every agent configuration file it saves, and can restore them."),
  `changelog.d/plugin-turn-on-confirmation.changed.md` ("Turning a plugin on now asks first, showing
  the exact change, because a plugin can run code when the agent starts.")

## Behaviour

### The roots

- `check_target(path, roots, known)` answers where a write may land, by spec Section 8: the path's
  canonical form (for a file that does not exist yet, the canonical form of its nearest existing
  folder joined with the remaining plain names) must lie inside the canonical config directory
  (`WriteRoot::Config`), inside a `.claude/` folder at any depth of a canonical known folder `k`
  (`ProjectConfig(d)`, `d` the folder holding that `.claude/`: `k` or a subfolder of it), or be
  exactly `<k>/CLAUDE.md` or `<k>/CLAUDE.local.md` (`ProjectInstructions(k)`). It refuses,
  with the matching fixed line: a path under a managed folder (`TEXT_MANAGED`, even when it is also
  under a root); a path with a `.git` component, without regard to case on macOS and Windows
  (`TEXT_OUTSIDE`); a path whose own form lies under a
  root while its canonical form does not (`TEXT_LINKS_OUT`); anything else (`TEXT_OUTSIDE`). It
  runs at every preview and again at every write, with the known folders of that moment.
- `config_route(path, roots, known)` routes by shape (spec Section 7, Decision 51). It answers
  `None` for a path under no config location (the config directory, a managed folder, a `.claude/`
  folder at any depth of a known folder, a known folder's `CLAUDE.md` and `CLAUDE.local.md`) and for
  a file there that is neither `settings*.json` nor Markdown (a hook's script). Under the config
  directory only the files directly in it (`settings*.json` and Markdown) and the kind folders
  directly in it (`<config>/agents/`, `<config>/commands/`, `<config>/skills/`,
  `<config>/output-styles/`, `<config>/rules/`, `<config>/projects/<slug>/memory/`) route; a path
  in any other folder under it (`<config>/plugins/**`, plugin caches, `<config>/todos/`) is `None`,
  so a plugin's `commands/x.md` or `settings.json` is no user item. Else `Ok` with the
  file's `ConfigEntry`: any `settings*.json` is `Settings` (`<config>/settings.json` and
  `<config>/settings.local.json` user, `settings.local.json` under a `.claude/` local, any other
  under a `.claude/` project); a Markdown file takes the kind its folder names (`agents/` an agent,
  `commands/` at any depth a command, any file of `skills/<name>/` a skill, `output-styles/` an
  output style, `rules/` at any depth instructions, `<config>/projects/<slug>/memory/` the memory of
  the known folder whose slug it is, `CLAUDE.md` and `CLAUDE.local.md` instructions), with level
  user under the config directory, local for `*.local.*` names, else project, and `folder` the one
  holding its `.claude/` (`<k>/sub` for `<k>/sub/.claude/agents/a.md`). `Err(TEXT_UNPLACED)` for a
  Markdown file whose folder names no kind (`<config>/notes.md`, `<k>/.claude/notes/a.md`, a memory
  folder whose slug is no known folder's), and `Err(line)` when `check_target` refuses the path
  (managed, links out); both open read-only. It decides by the canonical path alone; the origin of
  the grant plays no part.
- Folders Peroun creates (`agents/`, `commands/<ns>/`, `skills/<name>/`, `output-styles/`,
  `<k>/.claude/`) are made one level at a time, each checked with `symlink_metadata` to be a plain
  folder before the next, below an existing root folder; the config directory itself is never
  created.

### Previews

- `preview_with(deps, target, edits, base_hash)` (the command `config_preview`): the level's
  settings file (local `<k>/.claude/settings.local.json`, project `<k>/.claude/settings.json`, user
  `<config>/settings.json`; managed and command line answer `TEXT_MANAGED`) is checked, read up to
  `MAX_SETTINGS_BYTES` (a missing file is `{}` and a final line end, base `None`), and compared with
  `base_hash` (a mismatch answers a preview with the problem `TEXT_CONFLICT` and no id). The
  `SettingsEdit`s map to `peroun_config::Edit`s (`replaceHidden` to `Set`, `move` to `Move`); any
  string in an edit's value that holds `MASK` refuses the whole preview with `TEXT_MASK_SENT`; at a
  path whose value is masked now (`hidden` or `partly`), or under one, only `remove`, `removeAt`,
  `move` and `replaceHidden` are taken, and any other edit is refused ("Hidden values can only be
  replaced"), so a masked value is kept by the core's own copy. `apply`, `parse`, `settings` and the
  duplicate check run on the result, and `bypass_set(old, new)` (any key: the problem
  `TEXT_NO_BYPASS` at that path); `new_code(code_keys(old), code_keys(new))` gives the code changes,
  `lost_guards(guard_keys(old), guard_keys(new))` the lost guards (a mode both lost and new shown
  once, as new code), and `commands` shows each as "<place>: <`mask_words` of its text>"; when the
  old text does not parse, `code_keys(old)` and `guard_keys(old)` are empty and `bypass_set` takes
  `old` as `None`; the `env` values added or
  changed whose name or value looks secret give the names to confirm; the diff is `peroun_git`'s
  no-index diff of `masked_text` old and new (the editor's compare path, its limits and time-out),
  labelled with the file's name and level.
- A write that makes a higher level's `disableAllHooks: false` outrank a lower level's `true`
  (weighed in every known folder for a user file's `true`, in its own folder for a project or
  local file's) is a lost guard as removing the `true` is: one native confirmation, "All hooks
  turn back on", with the hooks it reaches, at the preview, the form save and the editor save; a
  cancel writes nothing. `<config>/settings.local.json` is not read for that list (spec,
  Amendments from the final review).
- The answer holds `problems`, `commands`, `reach` from `notice::reach_of(&written, deps.live)`
  (zeros until lane D), and a `previewId` only when there are no problems: the core holds
  `Held { entry, base_hash, bytes, then: None }` in `deps.state.previews` under
  `prv-<16 hex digits>`, at most `MAX_PREVIEWS` (the oldest dropped), each for `PREVIEW_TTL`.
- `preview_then_with(deps, target, edits, base_hash, then)` is the same for edits the core made
  itself (P8-T06's hook edits): it takes `peroun_config::Edit`s, skips only the rules for values
  from the webview (`MASK` and masked paths), runs every other check, and holds `then` with the
  bytes, which `save_with` runs after the write.
- `check_with(deps, viewer_id, text, ends)` (the command `config_check`) does the same for an editor
  tab of any config path (`config_route` of the viewer id's path; `None` answers `TEXT_OUTSIDE`):
  the text is encoded as `editor_save` would, checked (`settings` and `bypass_set` for a settings
  file; `check_markdown` and `markdown_bypass_set` for a Markdown file, whose warnings go to
  `warnings` and do not stop the save), its code changes found (`code_keys` or
  `markdown_code_keys`), and diffed masked; it holds nothing (`previewId: null`), since the editor
  saves its own text.

### The save

- `save_with(deps, preview_id)` (the command `config_save`) takes the held preview from
  `deps.state.previews` (gone or expired: `TEXT_REVIEW_EXPIRED`), then, under
  `deps.state.writer`: `check_target` again; reads the file again and answers `{ kind: "conflict" }`
  when its SHA-256 is not the held base (or the file appeared or went since); runs the checks again
  on the held bytes, `bypass_set` included (`{ kind: "invalid", problems }` on any problem);
  recomputes the code changes and lost guards from the old file as read now and the held bytes
  (a delete: every guard of the file) and, when there are any, asks `deps.consent.confirm_code`
  with each one's full text as a `CodeChange`, exactly as it will be written, secret-looking values
  included (spec Decision 52); a "turn back on" of `disableAllHooks` lists the hook commands of the
  user level and every known folder's project and local files, read now, each cut to its first
  line, in that order for as long as the whole text, with a last line "and N more hooks" for the
  rest (left out when none is left), still fits; a guard whose own lines do not fit refuses as
  below. When
  `confirm_fits(&confirm_text(&changes))` is `false` (P8-T02's pure functions, the very text the
  dialog shows), the save answers
  `{ kind: "invalid", problems: [{ path: "", message: TEXT_CONFIRM_TOO_LONG }] }` and asks nothing.
  Then it asks
  `confirm_secret` with the names of the secret-looking new values (either `false`:
  `{ kind: "cancelled" }`, nothing written); calls
  `deps.state.backups.before(path)`; writes (a replace through `peroun_edit::save::save` with the
  held base, a new file through `create`, a delete through `remove_file` after the backup); runs the
  held `then` against `deps.state.off`; computes the categories with
  `peroun_config::applies::changed` (or the item's kind for Markdown) and calls
  `deps.announce(&written)`; answers `{ kind: "saved", itemId }` with the item's id from
  `deps.state.ids.issue`. Any failure after the backup leaves the file as it was and answers the
  fixed line of the failure (Plan 5's: "The file is read-only", "The file is in use by another
  program", "The file could not be saved").
- `NativeConsent` shows the spec's dialogs with the system's message dialog: "Cancel" first and the
  default, the action button second; for `confirm_code` the title `TEXT_CONFIRM_CODE_TITLE` and the
  message `confirm_text(changes)` exactly (every hidden or control character shown as
  `<U+XXXX>` there); one
  dialog per save that lists every code change and lost guard in full, never masked
  (`TEXT_CONFIRM_CODE`), or every name, never a value (`TEXT_CONFIRM_SECRET`). Its answer is the
  dialog's return value in the core. It logs nothing it shows, and nothing it shows reaches the
  webview, an event or a log.

### The editor's saves

- `open_with(deps, item_id)` (the command `config_open`): the id's entry must pass `check_target`
  (or be managed, which opens read-only); `text_refused` answers `TEXT_SECRET_FILE` for it; else
  `deps.viewer.admit_config(path)` grants it with the `Config` origin, the id is pinned, and the
  canonical path is answered, which the workspace then opens as any granted file.
- `text_refused(path, roots, known)` answers `TEXT_SECRET_FILE` for a settings file that
  `config_route` names whose parsed value `is_masked` after `mask` (or that does not parse but holds
  a word `mask_words` would mask), else `None`; the viewer's text and byte reads and the editor's
  open refuse such a file through it, whatever its origin.
- `editor_save_config_with(deps, viewer_id, text, base_hash, ends)` serves every editor save of a
  path `config_route` names, whatever the grant's origin (a file tree, chat link or quick-open tab
  as much as a `Config` tab): under `deps.state.writer`, `check_target` (its line as Plan 5's
  read-only answer), then Plan 5's own checks and encoding, then on the encoded bytes the checks
  (`SaveOutcome::Invalid`, `bypass_set` and `markdown_bypass_set` included), the code and secret
  confirmations as `save_with` asks them (new code and lost guards from the file as read now, an
  old text that does not parse holding none, the dialog cap; `SaveOutcome::Cancelled`), the backup,
  the write through `peroun_edit::save::save`
  with `base_hash` (`Conflict` as Plan 5 answers it), and after it `deps.announce`. Every path
  `config_route` does not name saves exactly as before, through P8-T02's routing.

### Plan 3's plugin switch

- `plugin_on_change(id, scope)` answers the `CodeChange` of turning a plugin on: `place` "A plugin
  turned on at User level" (Project, Local for those scopes; "A plugin turned on where it is
  installed" for `None`) and `text` `"enabledPlugins": { "<id>": true }`.
- Plan 3's `switch` (`extensions/plugins.rs`), when it turns a plugin on and after its "not
  installed here" check, asks `ctx.consent.confirm(&ConsentRequest::TurnOnPlugin { id, scope })`
  before it runs the agent's command; `false` answers `JobError::declined()` and runs nothing. When
  `confirm_fits(&confirm_text(&[plugin_on_change(id, scope)]))` is `false` it answers
  `JobError::invalid(TEXT_CONFIRM_TOO_LONG)` and asks nothing. Turning a plugin off asks nothing
  (spec Decision 9). Install keeps its own native question, asked before the command, and is not
  asked twice. The dialog is P8-T02's: the code confirmation's title and message, "Cancel" first.

### New files and deletes

- `new_with(deps, target, kind, name)` (the command `config_new`): at the local level only
  settings and instructions may be made (`TEXT_LOCAL_KINDS` for an agent, command, skill or output
  style); `name` must match `NAME_PATTERN`; for a command it may be
  up to `MAX_NEW_DEPTH` names joined by `/` (folders) before the file's name. The path comes from
  the
  kind and level (agent `agents/<name>.md`, command `commands/<ns>/<name>.md`, skill
  `skills/<name>/SKILL.md`, output style `output-styles/<name>.md`, memory `<name>.md` in the
  project's memory folder; instructions ignore `name`: user `<config>/CLAUDE.md`, project
  `<k>/CLAUDE.md`, local `<k>/CLAUDE.local.md`), under `<config>` for user and memory and
  `<k>/.claude/` for project and local. An existing file answers a preview with the problem
  `TEXT_EXISTS`. The bytes are the spec's Section 7 templates with LF line ends (none sets a code
  key or a mode); the preview's diff runs from empty; the save creates the folders and the file.
- `delete_with(deps, item_id)` (the command `config_delete`): a preview whose diff runs to empty and
  whose save confirms every guard the file holds (a removed `disableAllHooks: true` or deny rule
  widens), backs the file up and removes it; a skill's `SKILL.md` is deleted with its folder only
  when the folder holds nothing
  else (`TEXT_SKILL_FILES` otherwise); a settings or instruction file may be deleted; a memory
  folder never is.
- `create(path, bytes, private)` opens the path with create-new semantics (never following a link;
  `O_NOFOLLOW` on Unix), mode `0600` when `private` (settings files) and the default otherwise,
  writes, flushes and, on Unix, flushes the folder; an existing path answers `EditError::Exists`;
  any failure after the open removes the partial file.

### Backups

- `Backups::before(path, now_ms)` copies the file's current bytes (nothing for a file that does not
  exist) to `<dir>/<id>/<ms>[-<n>].bak`, `<id>` the first 16 hex digits of the SHA-256 of the
  canonical path, with `<dir>/<id>/path` holding that path (UTF-8, written once); folders `0700`,
  files `0600` on Unix; skips the copy when the newest backup's bytes are equal; then keeps the
  newest `BACKUPS_PER_FILE` of that file and removes the oldest backups of any file until all fit in
  `MAX_BACKUP_BYTES`. `<dir>` is `<app data>/config-backups`; a save whose `backups.dir()` lies
  inside a write root (the config directory or a known folder's `.claude/`) answers "The file could
  not be saved" and writes nothing; one inside a known folder's other parts (the app's data folder
  under a known home folder) is fine. Pruning never removes the backup `before` just made.
- `backups_with(deps, item_id)` (`config_backups`) lists them newest first (`id` the file's stem,
  `ms`, `bytes`); `restore_with(deps, item_id, backup_id)` (`config_restore`) answers a preview
  whose
  bytes are the backup's and whose base is the file's current hash (a missing file: base `None`, the
  save creates it), with the same checks as any preview, so a backup that sets `bypassPermissions`
  where the file does not is refused with `TEXT_NO_BYPASS` and its code changes are confirmed at the
  save; `forget_backups_with` (`config_forget_backups`) removes that file's folder. Backups are
  reached through the item's id, so those of a deleted file are listed while its id lasts.
- `pick_folder(app)` (the command `config_pick_folder`) opens the core's folder dialog and answers
  the canonical absolute path, or `None`; nothing is granted by it.

### The ADR

`docs/adr/<n>-agent-configuration-writes.md`: context (Plan 3's rejection of direct writes, why the
agent's files have no command), the options (the agent's tool, a hidden session, direct writes),
the decision (spec Decisions 1, 9, 10, 11, 14, 22, 27, 28, 38 and 40: the roots, previews of exact
bytes, code-key confirmations in the core on every path, the skipping mode never written, config
files recognised by path whatever their origin, backups outside the write roots, ids instead of
paths), and the
consequences; ADR 0014 gains a "See also" line through `docs/adr/README.md` only.

## Interfaces

From P8-T02, copied verbatim (the types, the write rule, previews, backups and files):

```rust
// config/types.rs (P8-T02, frozen)
pub struct ConfigState { pub ids: ids::ConfigIds, pub previews: previews::Previews,
    pub writer: Mutex<()>, pub running: Mutex<()>, pub off: off::OffRecords,
    pub backups: backups::Backups }
impl ConfigState { pub fn new(backups_dir: PathBuf, records: PathBuf) -> ConfigState; }
pub struct ConfigEntry { pub path: PathBuf, pub level: Level, pub kind: ItemKind,
    pub folder: Option<PathBuf> }
pub struct Written { pub level: Level, pub folder: Option<PathBuf>, pub kind: ItemKind,
    pub categories: Vec<Category> }
pub struct CodeChange { pub place: String, pub text: String }  // full text: the native dialog only
// derives Clone, PartialEq, Eq; Debug prints `place` and the text's length, never the text
pub trait Consent: Send + Sync {
    fn confirm_code(&self, changes: &[CodeChange]) -> bool;
    fn confirm_secret(&self, names: &[String]) -> bool;
    fn confirm_run(&self, command: &str) -> bool; }
pub struct ConfigDeps<'a> { pub env: &'a Env, pub known: &'a [PathBuf],
    pub state: &'a ConfigState, pub viewer: &'a ViewerState, pub consent: &'a dyn Consent,
    pub live: &'a [LiveSession], pub announce: &'a dyn Fn(&Written), pub now_ms: u64 }
pub struct NativeConsent(pub AppHandle);                                // consent.rs (P8-T05)

// config/ids.rs (P8-T02, real)
impl ConfigIds { pub fn issue(&self, entry: ConfigEntry) -> String; pub fn pin(&self, id: &str);
    pub fn entry(&self, id: &str) -> Option<ConfigEntry>; }

// config/write.rs (P8-T05)
pub enum WriteRoot { Config, ProjectConfig(PathBuf), ProjectInstructions(PathBuf) }
pub fn check_target(path: &Path, roots: &Roots, known: &[PathBuf])
    -> Result<WriteRoot, &'static str>;
pub fn config_route(path: &Path, roots: &Roots, known: &[PathBuf])
    -> Option<Result<ConfigEntry, &'static str>>;      // None: not a config path; Err: read-only line
pub fn preview_with(deps: &ConfigDeps, target: &ConfigTarget, edits: &[SettingsEdit],
    base_hash: Option<&str>) -> Result<Preview, String>;
pub fn preview_then_with(deps: &ConfigDeps, target: &ConfigTarget, edits: &[Edit],
    base_hash: Option<&str>, then: Option<Then>) -> Result<Preview, String>;   // core-made edits
pub fn save_with(deps: &ConfigDeps, preview_id: &str) -> Result<ConfigSaved, String>;
pub fn check_with(deps: &ConfigDeps, viewer_id: &str, text: &str, ends: WriteEnds)
    -> Result<Preview, String>;
pub fn editor_save_config_with(deps: &ConfigDeps, viewer_id: &str, text: &str, base_hash: &str,
    ends: WriteEnds) -> Result<SaveOutcome, String>;
// config/previews.rs (P8-T05)
pub struct Held { pub entry: ConfigEntry, pub base_hash: Option<String>,
    pub bytes: Option<Vec<u8>>, pub then: Option<Then> }                 // bytes None: delete
pub enum Then { RecordOff(off::OffRecord), DropOff(String) }              // after the write
impl Previews { pub fn hold(&self, held: Held, now_ms: u64) -> String;
    pub fn take(&self, id: &str, now_ms: u64) -> Option<Held>; }
// config/backups.rs (P8-T05)
impl Backups { pub fn new(dir: PathBuf) -> Backups; pub fn dir(&self) -> &Path;
    pub fn before(&self, path: &Path, now_ms: u64) -> io::Result<()>;
    pub fn list(&self, path: &Path) -> Vec<Backup>;
    pub fn read(&self, path: &Path, id: &str) -> io::Result<Vec<u8>>;
    pub fn forget(&self, path: &Path) -> io::Result<()>; }
// config/files.rs (P8-T05)
pub fn text_refused(path: &Path, roots: &Roots, known: &[PathBuf]) -> Option<&'static str>;
pub fn open_with(deps: &ConfigDeps, item_id: &str) -> Result<String, String>;
pub fn new_with(deps: &ConfigDeps, target: &ConfigTarget, kind: ItemKind, name: &str)
    -> Result<Preview, String>;
pub fn delete_with(deps: &ConfigDeps, item_id: &str) -> Result<Preview, String>;
pub fn backups_with(deps: &ConfigDeps, item_id: &str) -> Result<Vec<Backup>, String>;
pub fn restore_with(deps: &ConfigDeps, item_id: &str, backup_id: &str) -> Result<Preview, String>;
pub fn forget_backups_with(deps: &ConfigDeps, item_id: &str) -> Result<(), String>;
pub fn pick_folder(app: &AppHandle) -> Option<String>;   // the core's folder dialog; canonical path
impl Consent for NativeConsent { /* this task: the spec's dialogs */ }

// Outside config/ (P8-T02, real), which the routing tests call
pub fn editor_open_routed(viewer: &ViewerState, id: &str, known: &[PathBuf], roots: &Roots)
    -> Result<EditorText, String>;                                          // editor/save.rs
pub fn editor_save_routed(deps: &ConfigDeps, id: &str, text: &str, base_hash: &str,
    ends: WriteEnds) -> Result<SaveOutcome, String>;                        // editor/save.rs
pub fn text_allowed(granted: &Granted, roots: &Roots, known: &[PathBuf])
    -> Result<(), String>;                                                  // viewer/read.rs
impl ViewerState { pub fn admit_config(&self, path: &Path) -> Result<(String, Granted), String>; }

// Plan 5's grants, unchanged: a file-tree grant is `admit` of a path inside a known folder
// (origin `Known`); a chat-link grant is `admit` of a path the links store remembered (`Link`)
impl ViewerState { pub fn admit(&self, path: &str, links: &ResolvedPaths, known: &[PathBuf])
    -> Result<(String, Granted), String>; }                                 // viewer/access.rs
impl ResolvedPaths { pub fn new(cap: usize) -> Self;
    pub fn remember(&self, shown: String, root: PathBuf); }                 // links.rs

// peroun_config (P8-T03), besides those listed below
pub fn guard_keys(value: &Value) -> Vec<CodeKey>;
pub fn lost_guards(old: &[CodeKey], new: &[CodeKey]) -> Vec<CodeKey>;

// config/confirm.rs (P8-T02, frozen, real)
pub fn confirm_text(changes: &[CodeChange]) -> String;  // the native code confirmation's message
pub fn confirm_fits(text: &str) -> bool;                // MAX_CONFIRM_CHARS chars, MAX_CONFIRM_LINES
// config/consent.rs (P8-T05)
pub fn plugin_on_change(id: &str, scope: Option<peroun_cli::command::Scope>) -> CodeChange;

// extensions (Plan 3; the variant P8-T02's, frozen, real), as `peroun_lib` exports them
pub enum ConsentRequest { /* Plan 3's variants */ TurnOnPlugin { id: String, scope: Option<Scope> } }
pub fn consent_text(request: &ConsentRequest) -> (String, String, String);  // title, body, button
pub trait Consent: Send + Sync { fn confirm(&self, request: &ConsentRequest) -> bool; /* … */ }
impl ExtensionsCore { pub fn new(config: CoreConfig) -> ExtensionsCore;
    pub fn plugin_action(&self, req: PluginActionRequest) -> Result<String, JobError>; } // job id
pub struct PluginActionRequest { pub action: PluginAction, pub id: String,
    pub scope: Option<Scope>, pub folder: Option<String> }
// a test builds its core as `app/src-tauri/tests/ext_plugins.rs`'s `Harness` does
```

Also used: `peroun_config`'s `parse`, `apply`, `Edit`, `settings`, `code_keys`,
`markdown_code_keys`, `new_code`, `bypass_set`, `markdown_bypass_set`, `mask`, `mask_words`,
`is_masked`, `masked_text`, `check_markdown`, `changed` (signatures as P8-T03's and P8-T07's
Interfaces copy them); `reach_of(written: &Written, live: &[LiveSession]) -> Reach` (P8-T07);
`OffRecords::{add, drop}` (P8-T06); `ViewerState::admit_config(&self, path: &Path) ->
Result<(String, Granted), String>`; `peroun_edit::save::create(path: &Path, bytes: &[u8], private:
bool) -> Result<Stamp, EditError>` and `EditError::Exists`; `SaveOutcome::{Invalid, Cancelled}`;
the shared types `Preview`, `ConfigSaved`, `Backup`, `SettingsEdit`, `ConfigTarget`; the `TEXT_*`
lines and the host limits.

## Tests

- `every_root_is_writable`: a file in the config directory, in `<k>/.claude/`, in
  `<k>/sub/.claude/`, and `<k>/CLAUDE.md` and `<k>/CLAUDE.local.md` of a known folder.
- `paths_outside_the_roots_are_refused`: `<k>/notes.md`, a sibling of the config directory, `..`
  components, a folder that is not known.
- `links_out_of_a_root_are_refused` (Unix; Windows when links can be made): a file and a folder
  under a root that link out.
- `git_folders_are_refused`: `<k>/.claude/.git/config` and a config directory holding `.git`.
- `managed_folders_are_refused`: a managed folder placed under the config directory by the test's
  roots.
- `a_folder_no_longer_known_is_refused`: known at the preview, not at the save.
- `previews_hold_the_exact_bytes`: the bytes written equal the held bytes, and a different file's
  preview id is refused.
- `previews_expire_and_are_capped`: `PREVIEW_TTL` with an injected clock; `MAX_PREVIEWS` + 1 drops
  the oldest.
- `save_checks_the_hash_again`: a file changed, created or removed after the preview answers a
  conflict and is not written.
- `checks_run_again_at_the_save`: a held preview whose bytes fail the checks (made through the
  editor path with a bad text) answers `invalid` and writes nothing.
- `new_commands_need_confirmation`: one case of each code-key class, each asking once and listing
  every change in full: a new hook, a changed status line, an `apiKeyHelper`, `env.NODE_OPTIONS`,
  `enabledPlugins`, an added allow rule, `acceptEdits` as the default mode; in Markdown an agent's
  front matter `hooks` and a command file's new `!` line through `editor_save_config_with`; a
  restore of a backup that adds a hook, and one that adds `NODE_OPTIONS`; "Save" writes. A moved
  rule and a removed hook ask nothing. An `env.NODE_OPTIONS` whose value is a synthetic JWT, and a
  hook command holding `Bearer <JWT>`, reach `confirm_code` in full, unmasked, and the preview's
  `commands` masked.
- `guard_removals_need_confirmation`: removing `disableAllHooks: true` (by a preview, a restore and
  an editor save; the change lists the hook commands of the user and project files), removing a
  deny rule and an ask rule, `plan` to `default`, and deleting a settings file that holds a deny
  rule each ask once; adding a deny rule and `default` to `plan` ask nothing.
- `unknown_modes_need_confirmation`: `permissions.defaultMode` set to `acceptEdits` and to a made-up
  `autoApprove` ask; to `plan` asks nothing.
- `long_confirmations_are_refused`: the size is measured with `confirm_text` itself. A first save
  adding a hook with a short command `c`, against a fake that answers `false` and records the
  changes, gives the overhead `o = confirm_text(&recorded).chars().count() - c.chars().count()`;
  a hook command of `MAX_CONFIRM_CHARS - o` characters (one of them `é`) asks, and of one character
  more answers `TEXT_CONFIRM_TOO_LONG` and asks nothing. Likewise for lines: with `l` the lines of
  that first text, a command of `MAX_CONFIRM_LINES - l + 1` short lines asks and one line more is
  refused (`MAX_COMMAND_CHARS` is above `MAX_CONFIRM_CHARS`, so the command check never stops
  it). Each time
  the fake's recorded changes, passed to `confirm_text`, give exactly the length the test aimed at.
- `turning_back_on_lists_hooks_to_fit`: removing `disableAllHooks: true` with many short hooks
  across the user and project files lists hooks in order and ends with "and N more hooks", N the
  rest, and `confirm_text` of the recorded changes fits; with few hooks there is no such line.
- `turning_a_plugin_on_asks_first` (`ext_plugins.rs`, with its `Harness`): enabling an installed
  `a@m` at the user scope asks once, `TurnOnPlugin { id: "a@m", scope: Some(Scope::User) }`, after
  the list and before the agent's `plugin enable` command; a fake that answers `false` gives a
  declined job and no enable command (the calls are the list only); `true` runs it as before.
  Turning it off and installing ask no `TurnOnPlugin`; a plugin not installed here asks nothing.
- `plugin_on_change_names_the_entry`: `plugin_on_change("a@m", Some(Scope::Project))` has the place
  "A plugin turned on at Project level" and the text `"enabledPlugins": { "a@m": true }`; `None`
  says "where it is installed".
- Test support: the first `test(P8-T05)` commit deletes `crates/peroun-config/tests/smoke_b.rs` and
  `app/src-tauri/tests/config_stubs_b.rs` (their stubs are filled here), and updates Plan 3's tests
  that turn a plugin on (`ext_plugins.rs`, `ext_jobs.rs`, `ext_folders.rs`, `e2e_extensions.rs`): a
  fake consent that says no to everything now also declines turning on, so those cases answer yes
  to `TurnOnPlugin` or expect the declined job, and any list of seen requests gains it.
- `unparsed_old_files_hold_no_code`: an editor save over a settings file that does not parse, adding
  a hook that was in the broken text, asks; one setting `bypassPermissions` is refused.
- `default_mode_bypass_is_never_written`: `bypassPermissions` set by a crafted `preview_with`, by an
  editor save (settings and an agent's `permissionMode`), by a restore of a backup that holds it
  and by `replaceHidden` is refused with `TEXT_NO_BYPASS` and writes nothing; a file that already
  holds it keeps those bytes through an edit to another key.
- `masks_are_never_sent_back`: a `set` value, an `insert` value and a `replaceHidden` value holding
  `•••` are refused with `TEXT_MASK_SENT`.
- `masked_rules_move_and_remove`: a masked allow rule moves with `move` and goes with `removeAt`;
  its bytes are the file's own.
- `removed_commands_ask_nothing`.
- `cancelled_dialogs_change_nothing`: commands and secret values, each cancelled: no write, no
  backup, no notice.
- `secret_values_need_confirmation`: a new `env` value under `API_TOKEN` and a JWT-shaped value
  under `FOO` ask, naming the variables, never the values.
- `create_never_replaces` (`crates/peroun-edit/tests/create.rs`): an existing file, a link at the
  path, and a partial write removed after a failure.
- `settings_files_are_created_private` (Unix): `0600` for a new settings file, the default for an
  agent file.
- `folders_are_created_one_level_at_a_time`: `commands/a/b/` made under the config directory; a
  link in the way stops it.
- `new_items_use_their_templates`: each kind's bytes, path and level; instructions take fixed names.
- `names_are_checked`: `NAME_PATTERN` and `MAX_NEW_DEPTH` at N and N + 1; `../x`, `A`, `-x`.
- `deletes_keep_a_backup`.
- `skills_with_other_files_are_not_deleted`.
- `backups_are_made_before_each_write`: replace, delete and restore.
- `equal_backups_are_not_repeated`.
- `backups_are_pruned_by_count_and_bytes`: `BACKUPS_PER_FILE` + 1 and `MAX_BACKUP_BYTES` + 1.
- `restore_goes_through_the_write_rule`: a restore is a preview, backs up the current file, and is
  refused outside the roots.
- `backups_stay_out_of_the_config_dir`: a backup folder inside the config directory or a known
  folder's `.claude/` makes the save answer "The file could not be saved" and write nothing; one in
  a known folder that is the synthetic home (outside its `.claude/`) saves.
- `pruning_keeps_the_newest_backup`: at `MAX_BACKUP_BYTES` with one large file, the backup just
  made stays and older ones of other files go.
- `one_config_write_at_a_time`: two saves from two threads never interleave (the second sees the
  first's hash and answers a conflict).
- `config_open_grants_config_origin`: the viewer id's origin is `Config`; a managed file opens
  read-only with `TEXT_MANAGED`.
- `settings_with_secrets_do_not_open_as_text`.
- `editor_saves_of_config_ids_are_checked` (`config_editor_paths.rs`): a bad JSON text answers
  `invalid`, a new hook asks, a good save backs up and calls `announce`; an ordinary id saves as
  before.
- `file_tree_saves_of_config_files_are_checked`: `<k>/.claude/settings.json` and `<k>/CLAUDE.md`
  granted with the `Known` origin, as the file tree grants them, save through
  `editor_save_routed` only by the config rule (a new hook asks, a backup is made, `announce` is
  called); a chat-link grant of `<config>/settings.json` the same.
- `file_tree_saves_of_nested_claude_files_are_checked`: `<k>/sub/.claude/settings.json` with a new
  hook, `<k>/.claude/commands/a/b/c/d/e/f/g/h/i/x.md` (past `MAX_LIST_DEPTH`) and a skill's second Markdown
  file with a new `!` line, `<config>/settings.local.json` with a new allow rule, each granted as
  the file tree grants it, ask through `editor_save_routed` and are backed up; their entries name
  the level and folder the spec gives (`<k>/sub` for the first).
- `unplaced_config_files_open_read_only`: `<config>/notes.md` and `<k>/.claude/notes/a.md` open
  read-only with `TEXT_UNPLACED` and cannot be saved; `<k>/.claude/hooks/check.sh` saves through
  Plan 5's rule unchanged.
- `config_settings_with_secrets_never_reach_the_viewer`: a settings file under a config root with a
  secret value, granted as the file tree grants it, is refused by `text_allowed` and
  `editor_open_routed` with `TEXT_SECRET_FILE`; one without secrets opens.
- `editor_saves_take_the_writer_lock`: an editor save and a preview's save of one file from two
  threads never interleave.
- `local_level_holds_settings_and_instructions`: `new_with` at the local level for each other kind
  answers `TEXT_LOCAL_KINDS`.
- `form_edits_keep_line_ends`: a CRLF settings file keeps CRLF through a form save.
- `hidden_values_are_kept_or_replaced`: a save that touches another key keeps the hidden value byte
  for byte; `replaceHidden` replaces it; a `set` under it is refused.

## Steps

- [ ] Test author (blind): the tests above, from this file and the spec.
- [ ] Implement until green; write the ADR; `cargo xtask check`.
- [ ] Commits `test(P8-T05): …` and `feat(P8-T05): …`; review; set this task `done`.
