---
id: P8-T23
title: "Other agents' files"
plan: plan-8b-agent-configuration-follow-up
status: done
depends_on: [P8-T14]
test_commit: a2eae6bb409de7488f613340815b565e9ff88565
feat_commit: d43c24b0fb8e3b5054a2ec551cc6878dda1ab437
---

# P8-T23: Other agents' files

Lane E. Plan: `docs/plans/plan-8b-agent-configuration-follow-up.md`; spec Section 3 and the
Research table "Other agents' files" as P8-S2's E8 ruled it. For each agent Plan 6 added, the
configuration and instruction files its makers document, listed for a folder, and a file's text
with secret-looking values masked. Nothing is written.

## Files

- Modify: `crates/peroun-config/src/others.rs`, `app/src-tauri/src/config/others.rs`
- Tests: new `crates/peroun-config/tests/others.rs`, `app/src-tauri/tests/config_others.rs` (both
  read `fixtures/config/others/`). The test author deletes lane E's stub tests,
  `crates/peroun-config/tests/smoke_8b_e.rs` and `app/src-tauri/tests/config_stubs_8b_e.rs`, in the
  `test(P8-T23)` commit
- Changelog: `changelog.d/config-other-agents.added.md` ("The configuration view shows other
  agents' configuration files, read-only, with secret values hidden.")

## Behaviour

- **`AGENT_FILES`.** One `OtherSpec` per file or folder of the Research table as E8 ruled it, in
  the table's order: `Base::Home("…")` below the home folder; `Base::Var { name, home }` the
  variable's value from `env` when set to an absolute path, else `home` below the home folder;
  `Base::Project("…")` below the project; `Base::System("…")` below the system root;
  `Base::VarOrSystem { name, system }` the variable's value from `env` when set to an absolute
  path, else `system` below the system root (`gemini`'s `GEMINI_CLI_SYSTEM_SETTINGS_PATH`). The
  system root is `other_files`' `system` argument (`system_root(env)` in the app, P8-T14:
  `PROGRAMDATA`
  on Windows, `/Library/Application Support` on macOS, `/etc` on Linux; a temporary folder in
  tests), and a spec whose folder below it differs per system, as E8 records, is one row per system
  under `#[cfg]`. A pattern is a file name, or `dir/*.ext` or `dir/**/*.ext` (at most
  `MAX_LIST_DEPTH` folders). An agent moved out by E8 has no row.
- **`other_files(env, system, project)`.** For every spec of every agent: the files it names (a
  folder
  pattern walks with Plan 8's rules: no link followed out of its base, `MAX_SCAN_ENTRIES`), never a
  file whose name is on `SECRET_ONLY_FILES` (compared without regard to case), and never a folder
  of such a name entered (`kimi`'s `credentials`, `copilot`'s `mcp-oauth-config` and
  `mcp-secrets`), at most
  `MAX_OTHER_FILES` per agent; a fixed name that does not exist is listed with `exists: false`.
  Without a project, the `Project` specs are skipped. The home folder is `env`'s (`HOME`, or
  `USERPROFILE` on Windows), never the process's. `label` is the path below its base with `/`.
- **`masked_lines(text, notation)`.** For `Json` and `Jsonc` text that Plan 8's parser reads
  (comments removed first for `Jsonc`, line ends kept), Plan 8's `masked_text`; then `mask_words`
  on each line: a Markdown line or one with no quote whole, any other line on the text inside each
  quoted string that is not a name and on a trailing `#` or `//` comment, so a closing quote
  stays; and on each line every `"<name>": <value>`,
  `<name> = <value>` and `<NAME>=<value>` whose name `is_secret_name` accepts has its value replaced
  by `•••` (a quoted value to its closing quote, an unquoted one to the line's end or a `#`
  comment). A value that goes on past its line is masked to its end: a TOML `"""` or `'''`
  string to its closing delimiter, every line of it; for a secret name whose value starts on the
  next line (JSONC that did not parse, a line break after `:` or `=`), the next non-empty line
  as well; an array value (`[`) to its closing `]`, every string in it. A string that follows an
  argument naming a secret (`"--api-key"`, `"--token"`, as Plan 3's word rule names them) inside
  an array is masked too. The count is how many values were replaced or masked by any rule.
- **`other_agents_with(deps, ids, system, installed, folder)`.** Checks `folder` as the overview
  does; one
  `OtherAgent` per Plan 6 row (`peroun_agents::rows()`), in that order: `id`, `installed(id)` (the
  command, wired by P8-T14 in frozen `config/mod.rs`, passes true when Plan 6's `agents_infos` over
  the login `PATH` and `AGENT_PATHEXT` has `found` or `chosen` for the id), its files as
  `OtherFile`s with ids from `ids` (`oth-<n>`, each naming the canonical path, the base's canonical
  folder and the notation, at most
  `MAX_CONFIG_IDS`, oldest dropped first), `note` `TEXT_OTHER_UNDOCUMENTED` for an agent E8 moved
  out and `TEXT_OTHER_UNKNOWN` for a row `AGENT_FILES` does not know (a later Plan 6 row).
- **`other_text_with(ids, item_id)`.** The id must be one `ids` issued (else "Not a file Peroun
  listed"); the file is read only when the listing found it in place, its canonical name is not on
  `SECRET_ONLY_FILES`, and its canonical path, before and after the read, is the listed one and
  lies in its base's canonical folder with no sign-in name below it (`others::in_base`; spec
  amendment 4 of the final review), else "The file could not be read"; reads at most
  `MAX_OTHER_FILE_BYTES` (`cut` when the file is larger), decodes UTF-8 with or without a BOM
  (else `Err(TEXT_NOT_TEXT)`), and answers
  `masked_lines`' text and count. No path or value leaves unmasked; the read follows no link out of
  the file's base.
- **Never written.** The `oth-` ids live apart from Plan 8's `ConfigIds`, so no write path,
  `config_open`, `config_backups` or `config_delete` finds them ("Unknown item"); a file such as a
  project's `AGENTS.md` is only read here, whatever the file tree does with it.

## Interfaces

Copied verbatim from P8-T14 and Plan 8:

```rust
pub enum OtherLevel { System, User, Project }                                     // others.rs
pub enum Notation { Json, Jsonc, Toml, Markdown }
pub enum Base { Home(&'static str), Var { name: &'static str, home: &'static str },
    Project(&'static str), System(&'static str),
    VarOrSystem { name: &'static str, system: &'static str } }
pub struct OtherSpec { pub agent: &'static str, pub level: OtherLevel, pub base: Base,
    pub pattern: &'static str, pub notation: Notation }
pub const AGENT_FILES: &[OtherSpec];
pub struct OtherFound { pub agent: &'static str, pub level: OtherLevel, pub label: String,
    pub path: PathBuf, pub notation: Notation, pub exists: bool, pub bytes: Option<u64> }
pub fn other_files(env: &peroun_paths::Env, system: &Path, project: Option<&Path>)
    -> Vec<OtherFound>;
pub fn system_root(env: &peroun_paths::Env) -> PathBuf;                         // P8-T14, real
pub fn masked_lines(text: &str, notation: Notation) -> (String, usize);
pub fn masked_text(doc: &Doc) -> String; pub fn mask_words(text: &str) -> String;  // Plan 8
pub fn is_secret_name(name: &str) -> bool;                                         // peroun_cli
#[derive(Default)]
pub struct OtherIds { /* oth-<n> → path and notation, for the app run */ }      // config/others.rs
pub fn other_agents_with(deps: &OverviewDeps<'_>, ids: &OtherIds, system: &Path,
    installed: &dyn Fn(&str) -> bool, folder: Option<&str>) -> Result<OtherAgents, String>;
pub fn other_text_with(ids: &OtherIds, item_id: &str) -> Result<OtherText, String>;
pub struct OtherFile { pub id: String, pub level: OtherLevel, pub label: String,
    pub path: String, pub exists: bool, pub bytes: Option<u64>, pub problem: Option<String> }
pub struct OtherAgent { pub id: String, pub installed: bool, pub files: Vec<OtherFile>,
    pub note: Option<String> }
pub struct OtherAgents { pub agents: Vec<OtherAgent> }
pub struct OtherText { pub text: String, pub masked: u32, pub cut: bool }    // config/types.rs
pub fn rows() -> &'static [AgentRow];                                       // peroun_agents
```

## Tests

- `agent_files_from_a_synthetic_home` (`crates/peroun-config/tests/others.rs`): with an `Env` whose
  home is a temporary copy of every `fixtures/config/others/<agent>/home` (merged; the agents'
  names do not clash there) and, one agent at a time, a copy of its `project`, every row of
  `AGENT_FILES` is found where E8 says, with its notation and label; missing fixed names are listed
  `exists: false`.
- `overrides_by_variable`: `CODEX_HOME`, `COPILOT_HOME`, `VIBE_HOME`, `OPENCODE_CONFIG`,
  `GEMINI_CLI_HOME`, `QWEN_HOME` and `KIMI_CODE_HOME` set to temporary paths move their files; a
  relative value is ignored.
- `secret_only_files_are_never_listed`: over the fixtures, no listed path's name is on
  `SECRET_ONLY_FILES` and nothing below `credentials`, `mcp-oauth-config` or `mcp-secrets` is.
- `system_files_below_the_given_root`: with a temporary `system` folder holding E8's system file,
  `gemini`'s system row is found there; `GEMINI_CLI_SYSTEM_SETTINGS_PATH` set to a temporary file
  wins over it, and a relative value falls back to the root; no path outside the temporary folders
  is asked about (a `system` that does not exist lists the row `exists: false`).
- `secret_only_files_are_never_listed`: `auth.json`, `oauth_creds.json`, `.env` and `.ENV` in every
  folder are absent even when a pattern would match.
- `masked_json_values`: a settings file with `"apiKey": "FAKE…"`, a made-up token in a string and
  a `Bearer` header shows `•••` for each and counts three; other values stay.
- `masked_toml_and_env_lines`: `api_key = "FAKE…"`, `token=FAKE…  # note`, `OPENAI_API_KEY=FAKE…`
  are masked to the quote, the comment and the line's end; a `Jsonc` file with comments is masked;
  a TOML `api_key = """` string over three lines has all three masked; a JSONC file that does
  not parse with `"token":` and its value on the next line has that line masked; `args =
  ["--api-key", "FAKE…"]` in TOML and `"args": ["--token", "FAKE…"]` in JSON show `•••` for the
  value and keep the flag.
- `masks_follow_the_word_rule`: a command line with `--token FAKE…` in TOML has the token masked
  by Plan 3's word rule inside its quotes, and its closing quote stays.
- `other_files_are_capped`: `MAX_OTHER_FILES` and one more commands list `MAX_OTHER_FILES`.
- `other_agents_list_for_a_folder` (`app/src-tauri/tests/config_others.rs`): one entry per Plan 6
  row in order, `installed` from the closure, files for the known folder; a folder Peroun does not
  know answers Plan 8's line.
- `everywhere_lists_user_and_system`: `None` lists no project file.
- `other_text_is_masked_and_capped`: the text equals `masked_lines`; a file of
  `MAX_OTHER_FILE_BYTES` + 1 bytes is `cut`; a BOM is dropped.
- `non_text_files_say_so`: invalid UTF-8 answers `TEXT_NOT_TEXT`.
- `other_ids_are_never_written`: an `oth-` id given to `open_with`, `delete_with`, `backups_with`,
  `restore_with` and `editor_save_routed` answers a refusal, and no file changes.
- `undocumented_agents_say_so`: an agent E8 moved out has `TEXT_OTHER_UNDOCUMENTED` and no files;
  a Plan 6 id `AGENT_FILES` lacks has `TEXT_OTHER_UNKNOWN`.
- `installed_follows_plan_6`: the closure's answer is passed through.
- Test support: the `test(P8-T23)` commit deletes `crates/peroun-config/tests/smoke_8b_e.rs` and
  `app/src-tauri/tests/config_stubs_8b_e.rs`.

## Steps

- [ ] Test author (blind): the tests above, from this file, the spec and the fixtures; delete lane
  E's stub tests in the same commit.
- [ ] Implement until green; `cargo xtask check`.
- [ ] Commits `test(P8-T23): …` and `feat(P8-T23): …`; review; set this task `done`.
