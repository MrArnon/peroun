---
id: P3-T02
title: "The peroun-cli crate and runner"
plan: plan-3-plugins-and-mcp
status: done
depends_on: [P3-S1]
test_commit: 785aac21e7d88cc1bcadaef1ee25a9dac1741584
feat_commit: 5b4221484e65dfaae5c3db7767c83257690c9f5d
---

# P3-T02: The peroun-cli crate and runner

A new crate runs the agent's own `plugin` and `mcp` subcommands safely: typed commands with exact
argument lists, validation before anything runs, a runner with limits, and a text cleaner every
later parser uses.

**Files:** `crates/peroun-cli/Cargo.toml`, `crates/peroun-cli/src/{lib.rs,command.rs,run.rs,text.rs}`,
`crates/peroun-cli/src/bin/cli_fake.rs`, and the module files `src/plugins.rs`,
`src/marketplaces.rs`, `src/mcp.rs`, `src/mcp_spec.rs` holding only a one-line module doc comment
(their lanes fill them); `app/src-tauri/Cargo.toml` (path dependency on `peroun-cli`);
`Cargo.lock`. Tests: `crates/peroun-cli/tests/{command,run,text}.rs`.

## Behaviour

- `lib.rs` declares `pub mod command; pub mod run; pub mod text; pub mod plugins; pub mod
  marketplaces; pub mod mcp; pub mod mcp_spec;` and nothing else. Callers use module paths; there
  are no re-exports, so later tasks never edit `lib.rs`.
- Dependencies: `serde` (derive), `serde_json`, `peroun-paths`, `peroun-secrets` (used by later
  lanes for keychain entry ids), and `nix` (signal) on Unix. No other dependency, so no later
  task edits this manifest or the lockfile.
- `cli_fake` is a test helper binary (see Interfaces); it is never bundled.

## Interfaces

```rust
// command.rs
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Scope { User, Project, Local }
impl Scope { pub fn as_arg(self) -> &'static str }            // "user" | "project" | "local"

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InvalidInput(pub &'static str);                    // a fixed message, shown as is
impl std::fmt::Display for InvalidInput { /* writes the message */ }

#[derive(Debug, Clone, PartialEq, Eq)] pub struct PluginId(/* private */);
impl PluginId {
    pub fn parse(s: &str) -> Result<PluginId, InvalidInput>;  // InvalidInput("not a plugin id")
    pub fn as_str(&self) -> &str;
    pub fn name(&self) -> &str;
    pub fn marketplace(&self) -> &str;
}
#[derive(Debug, Clone, PartialEq, Eq)] pub struct Name(/* private */);   // server or marketplace
impl Name { pub fn parse(s: &str) -> Result<Name, InvalidInput>; pub fn as_str(&self) -> &str; }
// InvalidInput("not a valid name")
#[derive(Debug, Clone, PartialEq, Eq)] pub struct Source(/* private */); // marketplace source
impl Source { pub fn parse(s: &str) -> Result<Source, InvalidInput>; pub fn as_str(&self) -> &str; }
// InvalidInput("not a valid source")

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CliCommand {
    PluginList { available: bool },
    PluginDetails { id: PluginId },
    PluginInstall { id: PluginId, scope: Scope },
    PluginUninstall { id: PluginId, scope: Scope },
    PluginEnable { id: PluginId, scope: Option<Scope> },
    PluginDisable { id: PluginId, scope: Option<Scope> },
    PluginUpdate { id: PluginId, scope: Option<Scope> },
    MarketplaceList,
    MarketplaceAdd { source: Source },
    MarketplaceRemove { name: Name },
    MarketplaceUpdate { name: Option<Name> },
    McpList,
    McpGet { name: Name },
    McpAddJson(McpAddJson),
    McpRemove { name: Name, scope: Scope },
}
#[derive(Debug, Clone, PartialEq, Eq)] pub struct McpAddJson(/* private: name, compact json, scope */);
impl CliCommand {
    /// Refuses a value that is not a JSON object, or one with a top-level "env" or "headers" key:
    /// InvalidInput("secret values must go through the keychain").
    pub fn mcp_add_json(name: Name, server: &serde_json::Value, scope: Scope)
        -> Result<CliCommand, InvalidInput>;
    pub fn args(&self) -> Vec<String>;
    pub fn stdin(&self) -> Option<Vec<u8>>;        // McpAddJson: the compact JSON; else None
    pub fn access(&self) -> Access;
    pub fn timeout(&self) -> std::time::Duration;
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)] pub enum Access { Read, Write }

// run.rs
pub const STDOUT_LIMIT: usize = 32 * 1024 * 1024;
pub const STDERR_LIMIT: usize = 64 * 1024;
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RunSpec {
    pub program: std::path::PathBuf,
    pub args: Vec<String>,
    pub cwd: std::path::PathBuf,
    pub env_set: Vec<(String, String)>,
    pub env_remove: Vec<String>,
    pub timeout: std::time::Duration,
    pub stdout_limit: usize,
    pub stdin: Option<Vec<u8>>,                    // written to the child, then closed
}
pub fn spec_for(cmd: &CliCommand, program: &std::path::Path, cwd: &std::path::Path) -> RunSpec;
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Output { pub code: Option<i32>, pub stdout: Vec<u8>, pub stderr: String,
    pub stderr_truncated: bool }
impl Output {
    pub fn success(&self) -> bool;                    // code == Some(0)
    pub fn first_error_line(&self) -> Option<String>; // first non-empty stderr line, clean_line, 300 bytes
}
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RunError { NotFound, Timeout(std::time::Duration), TooLarge, Spawn }
impl std::fmt::Display for RunError { /* fixed phrases below */ }
pub fn run(spec: &RunSpec) -> Result<Output, RunError>;

// text.rs
pub fn clean(s: &str, max_bytes: usize) -> String;
pub fn clean_line(s: &str, max_bytes: usize) -> String;
```

### Argument lists (binding; amended by the P3-S1 rulings)

The agent CLI's `--json` form is used wherever it exists: the result is one JSON object on the
last stdout line (`docs/spikes/s4-cli-shapes.md`). `marketplace update` with no name has no
`--json` form.

| Command | `args()` |
| --- | --- |
| `PluginList { available: false }` | `plugin list --json` |
| `PluginList { available: true }` | `plugin list --json --available` |
| `PluginDetails` | `plugin details <id>` |
| `PluginInstall` | `plugin install <id> --json --scope <s>` |
| `PluginUninstall` | `plugin uninstall <id> --json --scope <s>` |
| `PluginEnable` / `PluginDisable` | `plugin enable <id> --json` / `plugin disable <id> --json`, plus `--scope <s>` when given |
| `PluginUpdate` | `plugin update <id> --json`, plus `--scope <s>` when given |
| `MarketplaceList` | `plugin marketplace list --json` |
| `MarketplaceAdd` | `plugin marketplace add <source> --json` |
| `MarketplaceRemove` | `plugin marketplace remove <name> --json` |
| `MarketplaceUpdate` | `plugin marketplace update` with no name; `plugin marketplace update <name> --json` with one |
| `McpList` | `mcp list` |
| `McpGet` | `mcp get <name>` |
| `McpAddJson` | `mcp add-json --scope <s> <name> -`, with the compact JSON on stdin (`stdin()`), so it never appears in argv |
| `McpRemove` | `mcp remove --scope <s> <name>` |

`access()` is `Read` for `PluginList`, `PluginDetails`, `MarketplaceList`, `McpList`, `McpGet`, and
`Write` for every other command. `timeout()`: 20 s for reads, 60 s for `McpList`; 300 s for
`PluginInstall`, `PluginUpdate`, `MarketplaceAdd`, `MarketplaceUpdate`; 120 s for the other writes.

### Validation

- `PluginId`: exactly one `@`; each side 1 to 128 bytes of `[A-Za-z0-9._-]`, starting with an ASCII
  letter or digit.
- `Name`: 1 to 128 bytes of `[A-Za-z0-9._:-]`, starting with an ASCII letter or digit.
- `Source`: 1 to 2048 bytes; no character below U+0020, no U+007F to U+009F, none of U+200B to
  U+200F, U+202A to U+202E, U+2060 to U+2064, U+2066 to U+2069, U+FEFF; does not start with `-` or
  whitespace and does not end with whitespace.

### Runner

- `spec_for` sets `env_set` to exactly `[("CLAUDE_CODE_DISABLE_NONESSENTIAL_TRAFFIC","1"),
  ("NO_COLOR","1"), ("TERM","dumb")]` in that order, `env_remove` to
  `peroun_paths::NESTED_SESSION_VARS`, `timeout` to `cmd.timeout()`, `stdout_limit` to
  `STDOUT_LIMIT`, `args` to `cmd.args()`, and `stdin` to `cmd.stdin()`. The host may append to
  `env_set` (for example the login-shell `PATH`).
- `run` starts `program` with `args`, in `cwd`, removing every `env_remove` name (compared
  case-insensitively on Windows) and then applying `env_set`; with `stdin` `None` the child's stdin
  is null, with `Some(bytes)` the bytes are written on their own thread and stdin is then closed;
  stdout and stderr are read on their own threads; no shell, no TTY. On Unix the child gets its own
  process group (`CommandExt::process_group(0)`), and a kill sends `SIGKILL` to the group; on
  Windows the child is killed.
- stdout above `stdout_limit` → kill, `Err(TooLarge)`. stderr keeps its first `STDERR_LIMIT` bytes,
  `stderr_truncated = true` when more came, and is decoded lossily and passed through `clean`.
- Past `timeout` → kill, `Err(Timeout(timeout))`. A program that does not exist →
  `Err(NotFound)`; any other spawn error → `Err(Spawn)`.
- `RunError` displays as: "The agent's command-line tool was not found", "Timed out after <n>
  seconds" (whole seconds, rounded up), "The output was too large", "Could not start the agent's
  command-line tool".

### Cleaner

- `clean` removes: ANSI CSI sequences (`ESC [` up to a final byte in `0x40..=0x7E`), OSC sequences
  (`ESC ]` up to BEL or `ESC \`), other two-byte `ESC` sequences; C0 controls except `\n` and
  `\t`; U+007F to U+009F; U+061C, U+200B to U+200F, U+202A to U+202E, U+2060 to U+2064, U+2066 to
  U+2069, U+FEFF. It turns `\r\n` into `\n` and drops a lone `\r`. When the result is longer than
  `max_bytes`, it is cut at the last char boundary at or below `max_bytes` and `…` is appended.
- `clean_line` does the same, then turns every run of whitespace (newlines and tabs included) into
  one space and trims both ends, before the cut.

### `cli_fake` (test helper)

Behaviour chosen by the `CLI_FAKE` environment variable:

| `CLI_FAKE` | Does |
| --- | --- |
| `echo` | prints one JSON line `{"args":[…],"cwd":"…","env":{…},"stdinClosed":<bool>}` and exits 0; `env` holds the values of `CLAUDE_CODE_DISABLE_NONESSENTIAL_TRAFFIC`, `NO_COLOR`, `TERM`, `CLI_FAKE_MARK` and `PATH` when set; `stdinClosed` is true when a read of stdin returns end of file at once |
| `exit:<n>` | prints `boom` and a newline to stderr, exits `n` |
| `sleep` | sleeps 60 s |
| `flood` | writes 40 MiB to stdout |
| `stderr-flood` | writes 1 MiB to stderr, exits 0 |
| `ansi` | writes `\x1b[31mred\x1b[0m` to stderr, exits 1 |
| `cat` | copies stdin to stdout, exits 0 |

## Tests

`tests/command.rs`:

- `plugin_list_args`: the two `PluginList` forms give exactly `["plugin","list","--json"]` and
  `["plugin","list","--json","--available"]`.
- `install_args_carry_scope`: `PluginInstall { a@m, Project }` gives
  `["plugin","install","a@m","--json","--scope","project"]`.
- `enable_without_scope_has_no_scope_flag`: `PluginEnable { scope: None }` gives
  `["plugin","enable","a@m","--json"]`; `Some(Local)` ends with `["--json","--scope","local"]`.
  `PluginUpdate` behaves the same way.
- `json_forms_used`: `PluginUninstall`, `PluginDisable`, `MarketplaceList`, `MarketplaceAdd` and
  `MarketplaceRemove` each contain `--json` once, as in the table.
- `marketplace_update_all_and_one`: `None` gives `["plugin","marketplace","update"]`; `Some(m)`
  gives `["plugin","marketplace","update","m","--json"]`.
- `mcp_add_json_args`: `mcp_add_json(srv, {"type":"http","url":"https://x.invalid"}, User)` gives
  `["mcp","add-json","--scope","user","srv","-"]`, and `stdin()` gives the bytes of
  `{"type":"http","url":"https://x.invalid"}`; every other command's `stdin()` is `None`.
- `mcp_add_json_refuses_env_and_headers`: objects with `env` or `headers`, and a JSON array, are
  refused with "secret values must go through the keychain".
- `plugin_id_validation`: accepts `a@m` and `a.b-c_d@m-1`; refuses `-a@m`, `a`, `a@b@c`, `a@`,
  `@m`, `a b@m`, `a@m\u{202e}`, a 129-byte name.
- `name_validation`: accepts `srv`, `plugin:x:y`, `a.b-c`; refuses `-srv`, `srv\n`, `""`, a
  129-byte name, `s rv`.
- `source_validation`: accepts `owner/repo#v1`, `./my market`, `https://example.invalid/m.json`;
  refuses `-x`, `" x"`, `"x "`, `x\ny`, `x\u{202e}`, a 2049-byte string.
- `access_and_timeouts`: every variant's `access()` and `timeout()` match the tables above.

`tests/run.rs` (uses `env!("CARGO_BIN_EXE_cli_fake")`):

- `spec_sets_traffic_color_and_term`: `spec_for(McpList, …).env_set` equals the three pairs in order
  and `timeout` is 60 s.
- `spec_removes_nested_markers`: `env_remove` contains `CLAUDECODE` and `CLAUDE_CODE_ENTRYPOINT`.
- `run_passes_args_cwd_and_env`: with `CLI_FAKE=echo` and `CLI_FAKE_MARK=1` in `env_set`, the
  reported args equal the spec's, the cwd canonicalises to the spec's, and `NO_COLOR`, `TERM`,
  `CLI_FAKE_MARK` have the set values.
- `removed_variable_absent_in_child`: `env_remove = ["PATH"]` → the report has no `PATH`.
- `stdin_is_closed`: `stdinClosed` is true.
- `stdin_bytes_are_passed`: `CLI_FAKE=cat` with `stdin: Some(b"{\"a\":1}")` → stdout is exactly
  those bytes.
- `nonzero_exit_returns_output`: `exit:3` → `Ok`, `code == Some(3)`, `stderr == "boom\n"`,
  `success()` false, `first_error_line() == Some("boom")`.
- `timeout_kills_and_reports`: `sleep` with a 500 ms timeout → `Err(Timeout(500 ms))` in under 5 s.
- `stdout_over_limit_is_too_large`: `flood` with `stdout_limit` 1 MiB → `Err(TooLarge)`.
- `stderr_truncated_at_limit`: `stderr-flood` → `stderr.len() <= STDERR_LIMIT + 3`,
  `stderr_truncated`.
- `missing_program_is_not_found`: a path that does not exist → `Err(NotFound)`, displayed as "The
  agent's command-line tool was not found".
- `stderr_is_cleaned`: `ansi` → `stderr` is `red`.
- `first_error_line_bounded`: an `Output` with 1,000 `x` on the first stderr line and blank lines
  before it → 300 bytes plus `…`.

`tests/text.rs`:

- `strips_ansi_csi_and_osc`: `"\x1b[1;31mA\x1b]8;;http://x\x07B\x1b]0;t\x1b\\C"` → `"ABC"`.
- `strips_controls_keeps_newline_tab`: `"a\u{0}b\tc\nd\u{7f}e\u{85}f"` → `"ab\tc\ndef"`.
- `strips_bidi_and_zero_width`: `"a\u{202e}b\u{200b}c\u{2066}d\u{feff}"` → `"abcd"`.
- `crlf_normalised`: `"a\r\nb\rc"` → `"a\nbc"`.
- `truncates_at_char_boundary_with_ellipsis`: `clean("ééé", 3)` → `"é…"`.
- `clean_line_collapses_whitespace`: `clean_line("  a\n\tb  c ", 100)` → `"a b c"`.

## Rulings

- No shell anywhere, on any OS. No `unsafe`. No dependency beyond those listed.
- Validation happens in the constructors; a `CliCommand` cannot hold an invalid value.
- The crate logs nothing.

## Steps

- [ ] Tests written blind and failing.
- [ ] Crate, module files and helper binary.
- [ ] `cargo xtask check` passes.
