---
id: P3-T08
title: "Host commands for MCP, health and sign-in"
plan: plan-3-plugins-and-mcp
status: done
depends_on: [P3-T04, P3-T05, P3-T06, P3-T07]
test_commit: 616180ef9e1127b8eca73a6a9d3da275d7a7842f
feat_commit: 5f1f98c66e4df628b4f9baee998c03fd01cf3286
---

# P3-T08: Host commands for MCP, health and sign-in

The MCP half of the core: list, details, add (form or pasted JSON) with secrets in the keychain,
remove, health checks on demand and on an interval while the MCP tab is watched, the user's own
health commands, and the sign-in terminal. It also registers the four session commands of P3-T06.

**Files:** `app/src-tauri/src/extensions/{mcp.rs,health.rs,settings.rs}` and additions to
`extensions/{core.rs,commands.rs,mod.rs}`, `app/src-tauri/src/lib.rs`, `app/src-tauri/src/pty.rs`;
Tests: `app/src-tauri/tests/{ext_mcp,ext_health,ext_login}.rs`.

## Interfaces

```rust
// additions to ExtensionsCore (CoreConfig gains the fields below)
pub struct CoreConfig {
    /* … P3-T07 fields … */
    pub secrets: std::sync::Arc<dyn peroun_secrets::SecretStore + Send + Sync>,
    pub mcp_helper: std::path::PathBuf,        // peroun-mcp-env beside the app binary
    pub settings_file: std::path::PathBuf,     // <app data>/extensions.json
    pub pick_program: std::sync::Arc<dyn Fn() -> Option<std::path::PathBuf> + Send + Sync>,
    pub clock: std::sync::Arc<dyn Fn() -> u64 + Send + Sync>,   // ms since the epoch
    pub sessions: std::sync::Arc<dyn Fn() -> Vec<(String, std::path::PathBuf)> + Send + Sync>,
                                               // open (not closed) agent sessions: key, folder
}
impl ExtensionsCore {
    pub fn mcp_list(&self, folder: Option<&str>) -> Result<String, JobError>;
    pub fn mcp_get(&self, name: &str, folder: Option<&str>) -> Result<String, JobError>;
    pub fn mcp_add(&self, req: McpAddRequest) -> Result<String, JobError>;
    pub fn mcp_remove(&self, name: &str, scope: Scope, folder: Option<&str>, in_keychain: bool)
        -> Result<String, JobError>;           // in_keychain: as the details showed it
    pub fn login_spec(&self, name: &str, folder: Option<&str>, cols: u16, rows: u16)
        -> Result<LoginTerminal, JobError>;
    pub fn health_settings(&self) -> HealthSettings;
    pub fn health_set_interval(&self, minutes: u32) -> Result<(), JobError>;
    pub fn health_watch(&self, on: bool, folder: Option<&str>) -> Result<(), JobError>;
    pub fn health_pick(&self, server: &str) -> Result<Option<HealthCommand>, JobError>;
    pub fn health_set_args(&self, server: &str, args: Vec<String>) -> Result<(), JobError>;
    pub fn health_remove(&self, server: &str) -> Result<(), JobError>;
    pub fn health_run(&self, folder: Option<&str>) -> Result<String, JobError>;
    pub fn tick(&self);                        // the scheduler's step; called each minute
    pub fn sessions_in_folder(&self, folder: &str) -> Result<Vec<String>, JobError>;
}

pub struct LoginTerminal { pub spec: peroun_pty::PtySpec, pub title: String,
    pub hint: Option<String> }
#[derive(serde::Serialize)] #[serde(rename_all = "camelCase")]
pub struct LoginOpened { pub pty_id: String, pub hint: Option<String> }

#[derive(serde::Deserialize)] #[serde(rename_all = "camelCase")]
pub struct McpAddRequest { pub name: String, pub scope: Scope, pub folder: Option<String>,
    pub server: McpAddServer }
#[derive(serde::Deserialize)] #[serde(tag = "kind", rename_all = "camelCase")]
pub enum McpAddServer {
    Stdio { command: String, args: Vec<String>, env: Vec<SecretPair> },
    Http { url: String, headers: Vec<SecretPair> },
    Sse { url: String, headers: Vec<SecretPair> },
    Json { json: String },
}
#[derive(serde::Deserialize)] pub struct SecretPair { pub name: String, pub value: String }
// SecretPair and McpAddRequest implement Debug by hand, printing values as "•••".

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HealthSettings { pub interval_minutes: u32,
    pub commands: std::collections::BTreeMap<String, HealthCommand> }
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct HealthCommand { pub program: String, pub args: Vec<String> }
// ConsentRequest::StoreInClear { name } (P3-T07) is asked by the add job
// settings.rs: which keychain entry belongs to which server; never sent to the webview
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct KeychainRecord { pub server: String, pub scope: Scope,
    pub folder: Option<String>,               // canonical for project and local; None for user
    pub entry: String,                        // an MCP entry id, never a value
    pub env_names: Vec<String>, pub header_names: Vec<String> }   // names only
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)] #[serde(rename_all = "camelCase")]
pub struct HealthResult { pub server: String, pub healthy: bool, pub line: String,
    pub ran_at_ms: u64 }

// commands.rs
#[tauri::command] ext_mcp_list(folder: Option<String>) -> Result<String, JobError>
#[tauri::command] ext_mcp_get(name: String, folder: Option<String>) -> Result<String, JobError>
#[tauri::command] ext_mcp_add(req: McpAddRequest) -> Result<String, JobError>
#[tauri::command] ext_mcp_remove(name: String, scope: Scope, folder: Option<String>,
    in_keychain: bool) -> Result<String, JobError>
#[tauri::command] ext_mcp_login(name: String, folder: Option<String>, cols: u16, rows: u16)
    -> Result<LoginOpened, JobError>
#[tauri::command] ext_health_settings() -> Result<HealthSettings, JobError>
#[tauri::command] ext_health_set_interval(minutes: u32) -> Result<(), JobError>
#[tauri::command] ext_health_watch(on: bool, folder: Option<String>) -> Result<(), JobError>
#[tauri::command] ext_health_pick(server: String) -> Result<Option<HealthCommand>, JobError>
#[tauri::command] ext_health_set_args(server: String, args: Vec<String>) -> Result<(), JobError>
#[tauri::command] ext_health_remove(server: String) -> Result<(), JobError>
#[tauri::command] ext_health_run(folder: Option<String>) -> Result<String, JobError>
#[tauri::command] ext_sessions_in_folder(folder: String) -> Result<Vec<String>, JobError>
// all take `app: AppHandle` first; lib.rs also registers agent_mcp_status, agent_mcp_reconnect,
// agent_mcp_toggle and agent_reload_plugins from P3-T06.
```

## Behaviour

### List and details

- `mcp_list` runs `mcp list` in the resolved folder (P3-T07 folder rule). While one runs for a
  folder, another call for the same folder returns the same job id and emits nothing new
  (coalesced). Result: `{ "servers": [McpServer…], "checkedAtMs": <clock at done> }`.
- `mcp_get` runs `mcp get <name>`; result `McpServerDetails`; `null` details → `parse` error.
  The parsed details are then enriched from the `KeychainRecord` for (name, the details' scope,
  folder): its `env_names` (stdio) or `header_names` (http, sse) are added to the parsed names
  without duplicates, and `in_keychain` becomes true. A wrapped stdio server without a record
  keeps `in_keychain` true and only the names the agent CLI printed. No keychain entry is read and
  no value enters the result, and the entry id never does either.
- **Free text is redacted, then bounded.** Every `message` and every error line a job of this file
  reports (`McpList`, `McpGet`, `McpAdd`, `McpRemove`, `HealthRun`) is taken whole (bounded only
  by `STDERR_LIMIT` or the output limit), goes through `peroun_cli::mcp::redact_detail`, and only
  then is cut, as in P3-T07: a cut first could split a secret so that redaction no longer
  recognises it.
- **Record lookup key.** The folder of a record and of every lookup is `None` for user scope,
  whatever folder the UI has chosen, and the canonical resolved folder for project and local
  scope.

### Add

1. Validate the name (`Name::parse`), the scope and folder, and build the spec: the form kinds
   build `McpSpec` directly (`env`/`headers` names to the spec, values to `McpSecrets`); `json`
   uses `mcp_spec::split_json`. `spec.validate()`. Any failure → `Err(invalidInput)`, no event,
   nothing run.
2. Queue an `mcpAdd` write job. When `peroun_cli::mcp::holds_secret(url, args)` is true (user
   info or a secret-named query parameter in any URL, a secret-named `NAME=value`, a secret
   flag's value; P3-T04), the job first asks
   `consent.confirm(StoreInClear { name })`, because the agent writes URLs and arguments to its
   config in clear; `false` → `declined`, nothing saved or run. A plain query, a fragment or a
   long name asks nothing. Servers that take a secret only as an argument can be added only this
   way: the wrapper starts the program without a shell, so a variable in an argument is never
   expanded. Then, for a `Stdio` spec, the job asks
   `consent.confirm(AddProgramServer { name, command, args: redact_args(args) })`; `false` →
   `declined`, nothing saved.
3. When the secrets are not empty: `entry = new_mcp_entry_id()`, `save_mcp(store, entry, secrets)`
   (a keychain failure → `failed` "Could not save the values in the keychain"), then a
   `KeychainRecord { server: name, scope, folder, entry, env_names, header_names }` (names only)
   is added to `extensions.json` (a write failure → `failed` "Could not record the keychain
   entry", and the entry is deleted again).
4. `add_json(spec, entry, mcp_helper)` → `CliCommand::mcp_add_json(name, json, scope)` → run. The
   JSON reaches the agent CLI on stdin (`mcp add-json … -`, P3-T02), never in argv.
5. A failed run deletes the entry and the record it saved. A done run emits `Changed { mcp }`; result
   `{ "message": … }` as in P3-T07.

### Remove

The agent CLI never shows a web server's `headersHelper`, so the record in `extensions.json` is
the only source for the entry; nothing is guessed from the CLI output.

An `mcpRemove` write job decides from the record alone, plus the `in_keychain` flag the UI passes
from the details it already loaded. It never runs `mcp get`, which would check (start) the
server. It looks up the `KeychainRecord` for (name, scope, folder key), then runs `mcp remove
--scope <s> <name>`. When that succeeds:

- with a record: `delete_mcp(record.entry)` and drop the record (a failure to delete is reported
  in the result's `message`, the job is still `done`);
- without a record and with `in_keychain` true: nothing is deleted and the `message` says "Peroun
  has no record of this server's saved values, so they were left in the keychain.";
- without a record otherwise: nothing more.

`Changed { mcp }`.

Shipped contract, as of P3-T12. A remove from a list row passes no scope and runs
`mcp remove <name>`, so the agent picks the one scope that has the server. A failed remove that
finds the server in several scopes fails with the code `manyScopes`. A `done` remove returns:

| Field | Value |
| --- | --- |
| `message` | The agent's `Removed MCP server <name> from <scope> config` line when present, else its first other line, never its `File modified:` line; a keychain note is appended |
| `keychain` | Present only when saved values stayed in the keychain: `"notDeleted"` when deleting them failed, `"left"` when Peroun has no record of them, could not update its settings, or could not tell which scope the server was removed from |

The UI branches on `manyScopes` and `keychain`, never on the message text.

### Values

No `SecretPair::value`, `McpSecrets` value or anything derived from one appears in an event, a
result, an error, a log line or a `Debug` string. The only places a value goes are
`SecretStore::set` and, through the helper, the server process.

### Health

- `extensions.json` (`settings_file`): `{"version":1,"intervalMinutes":<n>,"healthCommands":
  {"<server>":{"program":"…","args":[…]}},"keychainEntries":[{"server":"…","scope":"user",
  "folder":null,"entry":"mcp-…","envNames":["…"],"headerNames":["…"]}]}`, written atomically
  (temporary file, then rename), mode `0600` on Unix. A missing or unreadable file reads as interval
  0, no commands and no records. It never holds a value.
- `health_set_interval` accepts 0, 5, 15 and 60, else `invalidInput` "not a supported interval".
- `health_watch(true, folder)` records the watched folder; `false` clears it. `tick()` (the app
  calls it every 60 s from one timer thread) does nothing unless a folder is watched and the
  interval is not 0; when the interval has passed since the last scheduled check it submits
  `mcp_list(folder)` and, when commands exist, `health_run(folder)`.
- **No check runs on its own.** A check starts local programs (the agent CLI starts local-scope
  servers even in an untrusted folder), so only two things run one: a check the user starts
  (`mcp_list`, `health_run`), and `tick()` while the user has set a non-zero interval, which is the
  user's consent to timed checks. The interval is 0 (off) by default; the core never submits a
  check of its own otherwise.
- `health_pick(server)`: validates the name, calls `pick_program()` (in the app, the core opens the
  system file dialog itself); `None` → `Ok(None)`. Then asks
  `consent.confirm(HealthCommand { server, program, args: [] })` (keeping existing arguments if a
  command was set); declined → `Ok(None)`, nothing saved. Saves and returns the command.
- `health_set_args(server, args)`: at most 32 arguments of at most 1024 bytes without NUL; asks
  consent with the new full line; saves on consent.
- `health_run(folder)`: a read job that runs each command (absolute program that exists, else
  unhealthy "program not found") with `args`, cwd the resolved folder, the runner's scrubbed
  environment plus `env_extra`, stdin closed, a 10 s limit and a 64 KiB output limit. Exit 0 →
  healthy. `line` is the first non-empty stdout line, taken whole, through `redact_detail`, then
  `clean_line(_, 200)`, or "timed out" and "could not start" on those errors. Result:
  `HealthResult[]` sorted by server.

### Sessions in a folder

`sessions_in_folder(folder)` resolves the folder with the P3-T07 folder rule and returns the keys
of the open sessions whose folder canonicalises to it, in the order `sessions()` lists them; a
session folder that does not canonicalise is skipped. The UI uses it for "Turn off in this
folder", because `/var/…` and `/private/var/…` name one folder on macOS.

### Sign-in

`login_spec` validates the name and folder and returns the spec for the agent's own sign-in in the
resolved folder with the title `Sign in: <name>` and no hint. `ext_mcp_login` opens it with
`open_command` and returns the pty id and the hint.

## Shapes (recorded by P3-S1, agent CLI 2.1.358; see `docs/spikes/s4-cli-shapes.md`)

- Sign-in command: `<program> mcp login <name>`, `hint` `None`. It exists for HTTP and SSE
  servers; without a TTY it exits 1 with `Couldn't complete authentication for "<name>": this
  isn't an interactive terminal. …`, so it must run in a terminal tab. For a stdio server it exits
  1 with `"<name>" doesn't support OAuth login — it's only available for HTTP and SSE servers.`
  `--no-browser` prints the address instead of opening a browser; Peroun does not pass it.
- `mcp list` takes about 0.3 s per server it starts or contacts (2.3 s for 8 servers, 3.7 s with
  a scope conflict); the 60 s limit holds.
- `mcp remove --scope <s> <name>`: exit 0, `Removed MCP server <name> from <scope> config` and
  `File modified: <path>`. A name absent from that scope: exit 1, `No MCP server named "<name>" in
  <scope> scope` (project: `… in .mcp.json`).
- `mcp get` never shows a web server's `headersHelper` (P3-T05 Shapes), so the remove job takes
  the entry from the record in `extensions.json` (Remove, above), for every kind of server.

## Tests

Fakes as in P3-T07, plus `MemoryStore`, a fixed clock, a `pick_program` that returns a set path,
and a temporary settings file.

`tests/ext_mcp.rs`:

- `mcp_list_coalesced`: two calls for one folder while the first blocks → one job id, one run.
- `add_saves_secret_then_adds_json`: a stdio add with `TOKEN=fake-token-1234` → the store holds one
  `mcp-` entry with that value; `extensions.json` holds one `keychainEntries` record with the name,
  scope, entry id and `envNames` `["TOKEN"]` and no `fake-token-1234`; the runner's last args are
  `mcp add-json --scope user <name> -`, and its stdin holds JSON that names the helper, `run`, the
  entry, `--` and the real program, and holds no `fake-token-1234`.
- `add_secret_url_needs_consent`: an http add with URL `https://h.invalid/mcp?token=abc` →
  consent sees `StoreInClear { name }` first; declined → `declined`, nothing saved, nothing run;
  accepted → the add runs.
- `add_secret_args_need_consent`: a stdio add with args `["--api-key","x"]` → `StoreInClear`
  before `AddProgramServer`; the same for args `["db.mjs","postgresql://u:p@h.invalid/db"]` and
  for `["GITHUB_TOKEN=x"]`.
- `add_plain_query_needs_no_consent`: an http add with URL `https://h.invalid/mcp?page=2#top` →
  no consent call; the add runs.
- `add_error_redacted`: add-json exits 1 with stderr
  `invalid url https://h.invalid/?token=fake-token-1234` → the job error reads `token=•••` and
  holds no `fake-token-1234`.
- `add_failure_deletes_entry`: the add-json run exits 1 → the store is empty again and no record is
  left.
- `get_lists_keychain_names_for_wrapper`: `mcp get` answering `mcp-get-wrapper.txt` and a record
  for `demo-wrapper` (local, the known folder) with `envNames` `["FAKE_SECRET"]` → the result has
  `envNames` `["FAKE_SECRET"]`, `inKeychain` true, no entry id and no value; the store
  is never read.
- `get_marks_web_server_from_record`: `mcp get` answering `mcp-get-helper.txt` and a record for
  `demo-helper` (user) with `headerNames` `["Authorization"]` → `headerNames` `["Authorization"]`,
  `inKeychain` true.
- `remove_deletes_entry`: a record for `demo-wrapper` (local, the known folder) → after `remove`,
  the entry is gone from the store and the record from `extensions.json`; the runner received only
  `mcp remove --scope local demo-wrapper`.
- `remove_web_server_uses_record`: a record for `demo-helper` (user) → the recorded entry is
  deleted; the runner never received `mcp get`.
- `remove_user_server_with_folder_selected`: a user-scope record (folder `None`) and a remove
  sent with a folder chosen → the record is found and its entry deleted.
- `remove_without_record_reports_and_keeps`: no record and `in_keychain` true → the store keeps
  the entry and the result's `message` says it was left in the keychain; the runner never
  received `mcp get`.
- `sessions_in_folder_canonical`: sessions `a` (the known folder), `b` (the same folder through a
  symlink, Unix), `c` (another folder) and `d` (a folder that no longer exists) → `["a","b"]`; an
  unknown folder → `unknownFolder`.
- `stdio_add_asks_consent`: consent sees `AddProgramServer` with redacted args before any store
  write or run; declined → nothing saved, nothing run.
- `http_add_needs_no_consent`: an http add with a header runs without a consent call and uses
  `headersHelper`.
- `paste_json_adds_like_the_form`: a pasted stdio object with `env` gives the same store entry
  shape and add-json arguments as the form.
- `values_never_in_job_events`: across every test in this file, `add_error_redacted` included,
  no recorded event, result, error or `Debug` string contains `fake-token-1234`.

`tests/ext_health.rs`:

- `interval_runs_only_while_watched`: interval 5, not watched → `tick()` at +6 min runs nothing;
  watched → one `mcp list`; again at +7 min → nothing; at +11 min → another.
- `no_check_without_consent`: interval 0 (the default, from a missing settings file), watched →
  `tick()` at +6, +60 and +600 min runs nothing; setting interval 5 makes the next due `tick()`
  run one.
- `unsupported_interval_refused`: 7 → `invalidInput`.
- `health_command_runs_with_limit`: a command that sleeps → unhealthy "timed out" within 15 s; one
  that prints `ok\nmore` and exits 0 → healthy, `line == "ok"`.
- `health_line_redacted_before_cut`: a command that prints `"x"` 172 times, a space and
  `postgresql://u:fake-pass-long-enough@h.invalid/db` (173 characters before the URL; the prefix
  length places the cut inside the password, so a cut-then-redact host keeps `u:fake-pass-lo`) →
  `line` holds `postgresql://•••@` and no `fake`.
- `health_program_from_core_dialog`: `health_pick` uses `pick_program`'s path; consent sees it;
  declined → not saved.
- `health_settings_file_mode_and_shape`: after a pick and an interval change, the file parses to
  the documented shape (with `keychainEntries` empty); mode `0600` on Unix; a corrupt file reads
  as the defaults.

`tests/ext_login.rs`:

- `login_spec_args_and_title`: the sign-in program, arguments and hint from the Shapes section, the
  resolved folder, title "Sign in: <name>"; an invalid name → `invalidInput`.

## Rulings

- The secret store is reached only from job threads, never from a Tauri command's own thread.
- The scheduler runs nothing while no folder is watched, whatever the interval.
- `capabilities/default.json` is unchanged.

## Steps

- [x] Shapes section confirmed or replaced by P3-S1.
- [ ] Tests written blind and failing.
- [ ] MCP jobs, health, settings file, sign-in; every command registered in `lib.rs`.
- [ ] `cargo xtask check` passes.
