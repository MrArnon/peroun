---
id: P3-T07
title: "Host commands for plugins and marketplaces"
plan: plan-3-plugins-and-mcp
status: done
depends_on: [P3-T03, P3-T04]
test_commit: e0c067d32012a00eff4c3426abba9fee19c37f4a
feat_commit: 9de512b9d09566d9ed3f0c1a604e0d05502424a2
---

# P3-T07: Host commands for plugins and marketplaces

The core side of the manager: Tauri commands that queue the agent's plugin and marketplace
commands as jobs, check folders, ask for consent before an install, and report results as events
with fixed error phrases.

**Files:** `app/src-tauri/src/extensions/{mod.rs,core.rs,jobs.rs,folders.rs,consent.rs,errors.rs,
plugins.rs,commands.rs}`, `app/src-tauri/src/lib.rs` (module and command registration, state),
`app/src-tauri/src/{pty.rs,state.rs}` (titled command terminals); Tests:
`app/src-tauri/tests/{ext_jobs,ext_folders,ext_plugins,ext_terminal}.rs`.

## Interfaces

```rust
// extensions/core.rs — testable without Tauri
pub trait Runner: Send + Sync {
    fn run(&self, spec: &peroun_cli::run::RunSpec)
        -> Result<peroun_cli::run::Output, peroun_cli::run::RunError>;
}
pub struct CliRunner;                       // calls peroun_cli::run::run
pub trait Consent: Send + Sync { fn confirm(&self, request: &ConsentRequest) -> bool; }
pub struct CoreConfig {
    pub program: Option<std::path::PathBuf>,            // the agent CLI; None → NotFound
    pub home: std::path::PathBuf,
    pub env_extra: Vec<(String, String)>,               // appended to RunSpec::env_set
    pub runner: std::sync::Arc<dyn Runner>,
    pub consent: std::sync::Arc<dyn Consent>,
    pub known: std::sync::Arc<dyn Fn() -> Vec<std::path::PathBuf> + Send + Sync>,
    pub emit: std::sync::Arc<dyn Fn(ExtEvent) + Send + Sync>,
}
pub struct ExtensionsCore { /* private */ }
impl ExtensionsCore {
    pub fn new(config: CoreConfig) -> ExtensionsCore;
    pub fn folders(&self) -> Vec<String>;
    pub fn plugins(&self, folder: Option<&str>, available: bool) -> Result<String, JobError>;
    pub fn plugin_details(&self, id: &str, folder: Option<&str>) -> Result<String, JobError>;
    pub fn plugin_action(&self, req: PluginActionRequest) -> Result<String, JobError>;
    pub fn marketplaces(&self) -> Result<String, JobError>;
    pub fn marketplace_action(&self, req: MarketplaceActionRequest) -> Result<String, JobError>;
    pub fn install_terminal_spec(&self, id: &str, scope: peroun_cli::command::Scope,
        folder: Option<&str>, cols: u16, rows: u16) -> Result<(peroun_pty::PtySpec, String), JobError>;
    pub fn agent_terminal_spec(&self, folder: Option<&str>, cols: u16, rows: u16)
        -> Result<(peroun_pty::PtySpec, String), JobError>;
    pub fn wait_idle(&self);                            // for tests: returns when no job is left
}

#[derive(Debug, Clone, serde::Deserialize)] #[serde(rename_all = "camelCase")]
pub struct PluginActionRequest { pub action: PluginAction, pub id: String,
    pub scope: Option<peroun_cli::command::Scope>, pub folder: Option<String> }
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Deserialize)] #[serde(rename_all = "lowercase")]
pub enum PluginAction { Install, Uninstall, Enable, Disable, Update }
#[derive(Debug, Clone, serde::Deserialize)] #[serde(rename_all = "camelCase")]
pub struct MarketplaceActionRequest { pub action: MarketplaceAction, pub name: Option<String>,
    pub source: Option<String> }
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Deserialize)] #[serde(rename_all = "lowercase")]
pub enum MarketplaceAction { Add, Remove, Update }

// extensions/jobs.rs — every type Serialize, camelCase
pub enum ExtEvent { Job(JobEvent), Changed(Changed) }
pub struct JobEvent { pub job_id: String, pub kind: JobKind, pub state: JobState,
    pub result: Option<serde_json::Value>, pub error: Option<JobError> }
pub enum JobKind { Plugins, PluginDetails, PluginAction, Marketplaces, MarketplaceAction,
    McpList, McpGet, McpAdd, McpRemove, HealthRun }
pub enum JobState { Queued, Running, Done, Failed }      // lowercase
pub struct Changed { pub what: ChangedWhat }
pub enum ChangedWhat { Plugins, Marketplaces, Mcp }      // lowercase

// extensions/errors.rs
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)] #[serde(rename_all = "camelCase")]
pub struct JobError { pub code: ErrorCode, pub message: String }
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize)] #[serde(rename_all = "camelCase")]
pub enum ErrorCode { NotFound, Timeout, TooLarge, Spawn, Failed, NeedsTerminal, Declined,
    InvalidInput, UnknownFolder, Parse }
pub fn needs_terminal(out: &peroun_cli::run::Output) -> bool;

// extensions/consent.rs
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ConsentRequest {
    InstallPlugin { id: String, scope: peroun_cli::command::Scope },
    AddProgramServer { name: String, command: String, args: Vec<String> },   // args redacted
    HealthCommand { server: String, program: String, args: Vec<String> },
    RemoveMarketplace { name: String, plugins: Vec<String> },   // one line per plugin it takes
    StoreInClear { name: String },             // an MCP add whose URL or arguments hold a secret
}
pub fn consent_text(request: &ConsentRequest) -> (String, String, String); // title, body, ok label
pub struct DialogConsent { /* AppHandle */ }   // tauri-plugin-dialog, blocking, on the job thread

// extensions/commands.rs — events "ext-job" (JobEvent) and "ext-changed" (Changed)
#[tauri::command] pub async fn ext_folders(app: AppHandle) -> Result<Vec<String>, JobError>;
#[tauri::command] pub async fn ext_plugins(app: AppHandle, folder: Option<String>,
    available: bool) -> Result<String, JobError>;
#[tauri::command] pub async fn ext_plugin_details(app: AppHandle, id: String,
    folder: Option<String>) -> Result<String, JobError>;
#[tauri::command] pub async fn ext_plugin_action(app: AppHandle, req: PluginActionRequest)
    -> Result<String, JobError>;
#[tauri::command] pub async fn ext_marketplaces(app: AppHandle) -> Result<String, JobError>;
#[tauri::command] pub async fn ext_marketplace_action(app: AppHandle,
    req: MarketplaceActionRequest) -> Result<String, JobError>;
#[tauri::command] pub async fn ext_install_in_terminal(app: AppHandle, id: String,
    scope: peroun_cli::command::Scope, folder: Option<String>, cols: u16, rows: u16)
    -> Result<String, JobError>;                                   // the terminal's pty id
#[tauri::command] pub async fn ext_agent_terminal(app: AppHandle, folder: Option<String>,
    cols: u16, rows: u16) -> Result<String, JobError>;             // the terminal's pty id

// pty.rs
// PtyInfo gains `pub title: Option<String>` (serialized as "title", left out when None);
// the hub gains `open_command(spec: PtySpec, title: String) -> Result<String, String>` beside
// the resume path; such terminals have an empty session id.
```

## Behaviour

### Jobs

- Every `ext_*` command except `ext_folders` and `ext_install_in_terminal` validates its input
  synchronously (`Err(JobError)` with no event on failure), then returns a job id `job-<n>`, `n`
  counting from 1 per app run.
- Each job emits `queued` at once, `running` when it starts, then exactly one `done` (with
  `result`) or `failed` (with `error`).
- Writes (`peroun_cli::command::Access::Write`) run one at a time in submit order. Reads run beside
  them, at most four at once; more wait in submit order.
- After a `done` write, a `Changed` event follows the job's `done` event: `plugins` for plugin
  actions; `marketplaces` and `plugins` (two events) for marketplace actions. No `Changed` after a
  failed job.

### Results

| Kind | `result` on `done` |
| --- | --- |
| `plugins` | `peroun_cli::plugins::PluginList` |
| `pluginDetails` | `peroun_cli::plugins::PluginDetails` |
| `pluginAction`, `marketplaceAction` | `{ "message": <text> }`: the `message` field of the JSON object on the last non-empty stdout line, else that last non-empty line itself, through `peroun_cli::mcp::redact_detail`, then `clean_line` 300, or `""` |
| `marketplaces` | `Vec<peroun_cli::marketplaces::Marketplace>` |

A run that exits non-zero fails the job; a list that does not parse fails it with `parse`.

### Commands and folders

- Each job's `RunSpec` is `peroun_cli::run::spec_for(cmd, program, cwd)` with `env_extra` appended
  to `env_set`. In the app, `env_extra` is the login-shell `PATH`, plus, when Peroun was not
  started from a terminal, the login shell's agent variables, exactly as Inherit sessions get them
  (ADR 0009).
- Folder rule (`folders.rs`): with no folder, the command runs in `home`. Project and local scopes
  need a folder, else `invalidInput` "Choose a folder for this scope". A given folder is
  canonicalised and must equal one of the canonicalised `known()` folders (entries that fail to
  canonicalise are skipped), else `unknownFolder`. `folders()` returns that canonical list,
  sorted and without duplicates. In the app, `known()` is the list `known_repos` returns plus the
  folder of every live session.
- `install` and `uninstall` require a scope; `enable`, `disable` and `update` pass theirs if given
  (the UI passes the row's scope, because `update` without one changes only the innermost scope
  that holds the plugin). Ids, names and sources go through the `peroun_cli::command` parsers; their
  `InvalidInput` message becomes an `invalidInput` error.
- **Plugin list per folder.** `plugins` runs the list in the resolved folder (in `home` with no
  folder). The agent CLI returns the project and local installs of every folder, so the result
  keeps only rows with no `project_path` (user, managed and built-in rows) and, when a folder is
  given, rows whose `project_path` canonicalises to the resolved folder. A `project_path` that does
  not canonicalise drops its row. "Everywhere" (no folder) therefore shows rows without a folder
  only. The `available` list is not filtered.
- **Enable and disable are checked.** They are offered only for listed, installed rows, and the
  agent CLI reports success for ids that are not installed. So an `enable` or `disable` job first
  runs the list (as above) and fails with `invalidInput` "This plugin is not installed here" when no
  row has the id at the given scope; a `local` request also accepts a row of the same id at a
  wider scope (project or user) in the resolved folder, which is how "Turn off for me" disables a
  project plugin for one person. After a run that exits 0 it runs the list again and fails with
  `failed` "The agent did not change the plugin" unless the id's effective state in the folder now
  matches the action: the `enabled` of its row at the narrowest scope present (local, then
  project, then user).
- **Marketplace remove lists what it takes.** Removing a marketplace makes the agent uninstall its
  plugins in every scope and folder. A `remove` job first runs `plugin list --json` in `home`
  without the folder filter, collects the installed rows whose marketplace is the name, and asks
  `consent.confirm(RemoveMarketplace { name, plugins })`, one line per row: `<id>: <scope phrase>`,
  followed by the `project_path` in parentheses when it has one. `false` fails the job with
  `declined` and runs nothing else.
- **Consent.** An `install` job calls `consent.confirm(InstallPlugin { id, scope })` on its own
  thread before running anything. `false` fails the job with `declined`. Apart from marketplace
  remove (above), no other plugin or marketplace action asks.
- `install_terminal_spec` returns the spec for `<program> plugin install <id> --scope <s>` in the
  resolved folder, with the title `Install: <plugin name>`. `ext_install_in_terminal` opens it with
  `open_command` and returns the pty id.
- `agent_terminal_spec` returns the spec for the agent CLI with no arguments in the resolved
  folder, titled `Agent`, for settings the manager leaves to the agent's own panels.
  `ext_agent_terminal` opens it.

### Error phrases

| Code | Message |
| --- | --- |
| `notFound` | The agent's command-line tool was not found |
| `timeout` | Timed out after <n> seconds |
| `tooLarge` | The output was too large |
| `spawn` | Could not start the agent's command-line tool |
| `failed` | The command failed: <the first non-empty line of `Output::stderr`, taken whole, through `redact_detail`, then `clean_line` 300>, or "The command failed" when there is none |
| `needsTerminal` | This plugin runs an install command. Install it in a terminal to review that command first. |
| `declined` | Cancelled |
| `invalidInput` | the validator's message |
| `unknownFolder` | Not a folder Peroun knows |
| `parse` | Could not read the agent's answer |
| `manyScopes` | This server is set up in more than one scope. Open its details to choose which to remove. (an MCP remove without a scope, added in P3-T12) |

Text is always redacted before it is cut: `Output::first_error_line` is already bounded, so the host
does not use it for messages, and a cut first could split a secret (`postgresql://admin:secr…`) so
that redaction no longer recognises it. A failed `install` whose output satisfies `needs_terminal`
gets `needsTerminal` instead of `failed`. The enable and disable checks use their own messages:
`invalidInput` "This plugin is not installed here" and `failed` "The agent did not change the
plugin".

### Consent text

| Request | Title | Body | OK |
| --- | --- | --- | --- |
| `InstallPlugin` | Install plugin? | Install <id> for <scope phrase>? Plugins can run commands and programs on this computer. | Install |
| `AddProgramServer` | Add MCP server? | Add <name>? Sessions will start this program: <command> <args joined by spaces> | Add server |
| `HealthCommand` | Use this health command? | Peroun will run this program to check <server>: <program> <args joined by spaces> | Use command |
| `StoreInClear` | Store this value in clear? | This looks like a secret. It will be stored in clear in the agent's configuration and passed on the server's command line each time it starts. | Add anyway |
| `RemoveMarketplace` | Remove marketplace? | Remove <name>? The agent will also uninstall these plugins and delete their saved data: <one line per plugin>, or "No installed plugin comes from it." | Remove |

Scope phrases: user "you, everywhere"; project "everyone in this folder"; local "you, in this
folder". The cancel button is "Cancel". Every consent is the native dialog of the dialog plugin,
shown by the core, with custom buttons and "Cancel" first, so Cancel is the default button on macOS
(where the first button is the default) and Enter cancels there; Escape cancels everywhere. For
`StoreInClear`, Enter never chooses "Add anyway" on any platform; only an explicit click does. There
is no fallback window, and no webview window may grant consent. The body puts the program line on
its own line.

## Shapes (recorded by P3-S1, agent CLI 2.1.358; see `docs/spikes/s4-cli-shapes.md`)

- A `command`-source install with stdin closed and no `--yes` exits 1. stdout holds a notice of
  four lines (a heading naming the plugin and marketplace, the command, its mode, and `Not an
  interactive terminal, so the command was only displayed, not accepted. … pass -y/--yes …`), then
  `Installing plugin "<id>"...` (with `--json`, the JSON result line instead); stderr holds one line:
  `` <id> is installed by running a command on this machine (`<command>`) that has not been
  reviewed yet, so it was not run. … `` (`errors/install-needs-confirmation.txt`; stdout in
  `errors/install-needs-confirmation.stdout.txt`).
- `needs_terminal`: the exit code is not 0 and the lower-cased stdout or stderr contains
  `has not been reviewed`, `--yes` or `command_source_refused`.
- Text results of writes: `install` prints `Installing plugin "<id>"...✔ Successfully installed
  plugin: <id> (scope: <s>)` on one line; `update` prints `Checking for updates for plugin "<id>"…`
  first and the result on the second line; `marketplace add` and `update` print a progress word and
  the result on one line. A failed write prints `✘ Failed to …: <reason>` on stderr and usually
  nothing on stdout.
- `marketplace remove` uninstalls the marketplace's plugins in every scope; its message lists them.

## Tests

Fakes: a recording `Runner` (args, cwd, env, call order; canned `Output`s from `fixtures/cli/` or
errors; optionally blocking on a channel), a `Consent` that records requests and answers a set
value, `known()` from temporary folders, and an `emit` that records events.

`tests/ext_jobs.rs`:

- `job_events_in_order`: one read → `queued`, `running`, `done` with ids `job-1`; the next job is
  `job-2`.
- `writes_run_one_at_a_time`: two writes with a blocking runner → the second's `running` comes
  after the first's `done`; never two writes in the runner at once.
- `reads_run_beside_a_write`: a read submitted while a write blocks reaches `running` and `done`.
- `errors_use_fixed_phrases`: `NotFound`, `Timeout(20 s)`, `TooLarge`, `Spawn` and an exit 1 with
  stderr `boom` → each message in the table.
- `stderr_line_cleaned_in_error`: stderr `\x1b[31mbad\u{202e}\x1b[0m\nmore` → "The command failed:
  bad".
- `changed_event_after_write`: a done `enable` → `Changed { plugins }` after its `done`; a failed
  one → none; a done marketplace `remove` → `marketplaces` then `plugins`.

`tests/ext_folders.rs`:

- `user_scope_runs_in_home`: no folder → the runner's cwd is `home`.
- `project_scope_needs_known_folder`: `install` with scope project and no folder → `Err`
  `invalidInput` "Choose a folder for this scope", no event, no run.
- `folder_outside_known_refused`: an existing folder not in `known()` → `Err` `unknownFolder`.
- `symlink_out_of_known_refused` (Unix): `known/link` pointing outside and `known/../outside`
  → refused; `known` itself through a symlink to it → accepted.
- `folders_listed_canonical_and_deduped`: two spellings of one folder and a missing one → one
  entry.

`tests/ext_plugins.rs`:

- `plugins_list_runs_list_json`: args `["plugin","list","--json"]`; with no folder, the `done`
  result keeps rows 3, 5 and 6 of `EXPECTED.md`, which have no project path, and drops the
  others.
- `plugins_filtered_by_folder`: an inline list with a user row, a local row whose `projectPath`
  is the known folder (spelled through a symlink on Unix), a project row of another folder and a
  row with a missing folder → for the known folder, the user and local rows; with no folder, the
  user row only.
- `update_passes_row_scope`: an `update` request with scope project → args
  `["plugin","update","a@m","--json","--scope","project"]`; with no scope, no `--scope`.
- `action_message_from_json_line`: stdout `notice\n{"outcome":"ok","message":"Done \u001b[1mx"}`
  → result `{ "message": "Done x" }`; stdout without JSON (`marketplace update` with no name)
  `skipped one\n✔ Updated 1 marketplace\n` → its last non-empty line.
- `error_and_message_redacted`: an exit 1 with stderr `bad https://u:p@h.invalid/?token=abc` →
  "The command failed: bad https://•••@h.invalid/?token=•••"; a JSON `message` holding
  `Bearer abc` → `Bearer •••`.
- `error_redacted_before_cut`: an exit 1 with stderr `"x"` 268 times, a space and
  `postgresql://admin:fake-pass-long-enough@h.invalid/db` (269 characters before the URL; the
  prefix length places the cut inside the password, so a cut-then-redact host keeps
  `admin:fake-pass-lo`) → the error holds `postgresql://•••@` and no `fake`.
- `turn_off_for_me_disables_project_plugin_locally`: the list holds `a@m` at project scope only;
  `disable` with scope local runs `plugin disable a@m --json --scope local`; the second list shows
  the project row disabled → `done`.
- `enable_unknown_plugin_refused`: the list does not hold `a@m` → `failed` `invalidInput` "This
  plugin is not installed here"; enable never runs.
- `enable_checked_by_relisting`: enable exits 0 but the second list still shows the row disabled
  → `failed` "The agent did not change the plugin"; when it shows it enabled → `done`.
- `marketplace_remove_lists_every_scope`: the list holds a user, a project and a local row from
  `m` and one from another marketplace → consent sees `RemoveMarketplace { m, [three lines] }`
  with scope phrases and folders, before `marketplace remove` runs.
- `declined_marketplace_remove_runs_nothing`: consent `false` → `declined`; only the list ran.
- `available_adds_flag`: `["plugin","list","--json","--available"]`.
- `spec_env_has_extra_and_traffic_flag`: `env_extra` pairs follow the three standard pairs.
- `install_asks_consent_first`: consent sees `InstallPlugin { a@m, user }` before the runner is
  called; `consent_text` gives the table's title, body and OK label.
- `declined_install_runs_nothing`: consent `false` → `failed`, `declined`, "Cancelled"; no run.
- `needs_terminal_install_detected`: exit 1 with `errors/install-needs-confirmation.txt` as stderr
  → `needsTerminal` with its message.
- `marketplace_add_validates_source`: source `-x` → `Err` `invalidInput` "not a valid source"; no
  run, no event.
- `plugin_id_validated_before_queue`: id `a` → `Err` `invalidInput` "not a plugin id".

`tests/ext_terminal.rs`:

- `install_terminal_spec_args_and_title`: program, `["plugin","install","a@m","--scope","local"]`,
  the resolved folder, title "Install: a".
- `agent_terminal_spec_has_no_args`: program, no arguments, the resolved folder, title "Agent".
- `pty_info_has_title`: a terminal opened with `open_command` lists `title`; one opened by resume
  has none and serialises without the field.

## Rulings

- No job blocks the Tauri main thread; the consent dialog runs on the job's thread.
- Nothing logs CLI output.
- The webview gets no new capability; `capabilities/default.json` is unchanged.
- A consent's answer comes only from the native dialog's return value, read in the core on the
  job's thread; no Tauri command, event or webview window can answer one.

## Steps

- [x] Shapes section confirmed or replaced by P3-S1.
- [ ] Tests written blind and failing.
- [ ] Core, jobs, folders, consent, commands, titled terminals; registered in `lib.rs`.
- [ ] `cargo xtask check` passes.
