---
id: P3-T05
title: "MCP secrets in the keychain"
plan: plan-3-plugins-and-mcp
status: done
depends_on: [P3-T02]
test_commit: 51bc8ccf34e903810787d2fe854736cf72c3cf92
feat_commit: 5c53c1225d2c9cbc07c24373387df11f7ae04076
---

# P3-T05: MCP secrets in the keychain

Environment values and headers that the user enters for an MCP server are kept in one keychain
entry per server. The agent's config gets only a reference: a local program starts through
`peroun-mcp-env run`, a web server's headers come from `peroun-mcp-env headers`. ADR 0012 records
the rule.

**Files:** `crates/peroun-secrets/src/lib.rs`, `crates/peroun-secrets/src/bin/peroun-mcp-env.rs`,
`crates/peroun-secrets/Cargo.toml` (a second `[[bin]]`), `crates/peroun-cli/src/mcp_spec.rs`,
`xtask/src/bundle.rs`, `app/src-tauri/tauri.release.conf.json`,
`docs/adr/0012-mcp-secrets-and-consent-in-the-core.md`, `docs/adr/README.md`; Tests:
`crates/peroun-secrets/tests/mcp_entry.rs`, `crates/peroun-secrets/tests/mcp_env_bin.rs`,
`crates/peroun-cli/tests/mcp_spec.rs`, `xtask/tests/bundle_helpers.rs`.

## Interfaces

```rust
// peroun-secrets
#[derive(Clone, PartialEq, Eq, Default, serde::Serialize, serde::Deserialize)]
pub struct McpSecrets {
    pub env: std::collections::BTreeMap<String, String>,
    pub headers: std::collections::BTreeMap<String, String>,
}
impl std::fmt::Debug for McpSecrets { /* names only: McpSecrets { env: ["A"], headers: ["B"] } */ }
impl McpSecrets { pub fn is_empty(&self) -> bool; }
pub fn new_mcp_entry_id() -> String;            // "mcp-" + 24 lowercase hex digits
pub fn is_mcp_entry_id(id: &str) -> bool;       // the form above
pub fn save_mcp(store: &dyn SecretStore, id: &str, secrets: &McpSecrets) -> Result<(), String>;
pub fn load_mcp(store: &dyn SecretStore, id: &str) -> Result<Option<McpSecrets>, String>;
pub fn delete_mcp(store: &dyn SecretStore, id: &str) -> Result<(), String>;

// peroun-cli::mcp_spec
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum McpSpec {
    Stdio { command: String, args: Vec<String>, env_names: Vec<String> },
    Http { url: String, header_names: Vec<String> },
    Sse { url: String, header_names: Vec<String> },
}
impl McpSpec { pub fn validate(&self) -> Result<(), InvalidInput>; }
pub fn add_json(spec: &McpSpec, entry: Option<&str>, helper: &std::path::Path)
    -> Result<serde_json::Value, InvalidInput>;
pub fn split_json(pasted: &str) -> Result<(McpSpec, peroun_secrets::McpSecrets), InvalidInput>;

// xtask::bundle
pub const HELPERS: [&str; 2] = ["peroun-key", "peroun-mcp-env"];
```

## Behaviour

### Keychain entry

- One entry per server under the existing service `dev.peroun.desktop`, account = the entry id,
  value = the JSON of `McpSecrets`. `save_mcp`, `load_mcp` and `delete_mcp` refuse an id for which
  `is_mcp_entry_id` is false with "not an MCP entry", so these functions never touch a connection
  profile's key. `delete_mcp` of a missing entry is `Ok`.
- `new_mcp_entry_id` draws from `std::collections::hash_map::RandomState` and the current time; it
  needs no new dependency. Two calls never return the same id in one process.

### `peroun-mcp-env`

- `peroun-mcp-env run <entry> -- <program> [args…]`: loads the entry and starts `<program>` with
  its arguments and the inherited environment plus `env` from the entry (entry values win). Unix:
  `CommandExt::exec`. Windows: spawn, wait, exit with the child's code (1 when it has none).
  stdin, stdout and stderr are inherited, so the agent talks to the server directly.
- `peroun-mcp-env headers <entry>`: prints the entry's `headers` as one compact JSON object and a
  newline, exit 0.
- Errors go to stderr as fixed phrases, never with a value: usage → "usage: peroun-mcp-env run
  <entry> -- <program> [args…] | headers <entry>", exit 2; an invalid entry id → "invalid entry
  id", exit 2; no entry → "no secrets saved for this server", exit 1; a keychain error → "could
  not read the keychain", exit 1; a program that cannot start → "could not start the server
  program", exit 127.
- Debug builds read a test store from `PEROUN_KEY_TEST_STORE` (the same file format as
  `peroun-key`: a JSON object from id to the entry's text).

### Building the agent's JSON

- `validate`: program 1 to 4096 bytes, no control characters → else "the program is missing or not
  valid"; at most 64 arguments, each at most 4096 bytes, no NUL → "an argument is not valid"; URL
  absolute `http` or `https` with a host, at most 2048 bytes, no whitespace or controls → "not a
  valid web address"; environment names `[A-Za-z_][A-Za-z0-9_]{0,127}` → "not a valid variable
  name"; header names 1 to 128 token characters (letters, digits and ``!#$%&'*+-.^_`|~``) → "not a
  valid header name"; at most 64 of each → "too many entries"; no name twice (headers compared
  case-insensitively) → "a name appears twice".
- `add_json`, after `validate`:
  - `Stdio` without names: `{"type":"stdio","command":<command>,"args":[…]}`;
  - `Stdio` with names: `{"type":"stdio","command":<helper>,"args":["run",<entry>,"--",<command>,…]}`;
  - `Http` or `Sse` without names: `{"type":"http"|"sse","url":<url>}`;
  - with names: the same plus `"headersHelper": "\"<helper>\" headers <entry>"`.
  - `entry` must be `Some` exactly when there are names, and pass `is_mcp_entry_id`; else "keychain
    entry does not match the values". The result never has an `env` or `headers` key.
- `split_json` takes one server object as pasted: `type` (`stdio`, `http`, `sse`; `stdio` when
  absent and `command` is present), `command`, `args` (strings), `env` (string to string), `url`,
  `headers` (string to string). Any other key → "this JSON has fields Peroun cannot add yet". Not
  an object → "paste one server as a JSON object". The values go into `McpSecrets`, the names into
  the spec, in sorted order.

### Shipping

`bundle::prepare` builds and stages every name in `HELPERS` the way it stages `peroun-key` today,
and `tauri.release.conf.json` lists each as an `externalBin`.

### ADR 0012

`docs/adr/0012-mcp-secrets-and-consent-in-the-core.md` (MADR, status Accepted on approval) records:
secrets entered for MCP servers live in the keychain and reach servers through the helper; the
parsers keep names only; values cross IPC once, webview to core, write-only; actions that make code
run are confirmed by a native dialog the core shows (P3-T07, P3-T08); Peroun records which entry
belongs to which server in `extensions.json` (the entry id and the variable and header names, never
a value), because the agent CLI never shows a `headersHelper`; the consequences (servers added in
Peroun need the helper; existing plain-text values are shown redacted, not moved; an entry missing
from the record is reported, not guessed). Add the row to `docs/adr/README.md`.

## Shapes (confirmed by P3-S1, agent CLI 2.1.358; see `docs/spikes/s4-cli-shapes.md`)

- `mcp add-json --scope user <name> '{"type":"http","url":…,"headersHelper":"\"<helper>\" headers
  <entry>"}'` is accepted (`Added http MCP server <name> to user config`), and the same for `sse`.
  A helper path with a space, quoted as above, works.
- The agent runs the helper for `mcp list`, for `mcp get` and in every session that connects the
  server (the SDK probe saw it run without any prompt), reads one JSON object of headers from its
  stdout, and sends them: the test server received `Authorization: Bearer <value>` from the helper.
  With a helper that supplies `Authorization`, the agent turns off its OAuth fallback, so a 401 is
  "Failed to connect", not "Needs authentication".
- The agent never prints the `headersHelper` value: not in `mcp get`, not in `mcp list`, so the
  entry of a web server cannot be read back from the agent CLI. P3-T08 therefore records every entry
  it creates in a name-to-entry map in `extensions.json` (server name, scope, folder, entry id and
  the variable and header names, never a value) and removes entries only through that map.
- A stdio server whose `command` is the wrapper and whose `args` are
  `["run", <entry>, "--", <program>, …]` starts through it (`mcp list` and `mcp get` reported it
  connected, and the server saw the wrapper's variable). `mcp get` shows `Command: <helper path>`
  and `Args: run <entry> -- <program> …`, which P3-T04's wrapper rule reads.
- `add-json` also reads the JSON from stdin when the argument is `-`; with stdin closed it fails
  with `There is no JSON on stdin. …`. Peroun uses the `-` form and writes the JSON to stdin
  (P3-T02), so a URL or argument never sits in argv where other local processes can read it.
- A name that already exists in the same scope fails with exit 1 and
  `MCP server <name> already exists in <scope> config` on stderr; the same name in another scope
  is accepted.

## Tests

`crates/peroun-secrets/tests/mcp_entry.rs` (with `MemoryStore`):

- `entry_round_trip`: save, load equal; delete, load `None`; delete again `Ok`.
- `entry_ids_are_unique_and_valid`: 1,000 ids are distinct, each passes `is_mcp_entry_id` and
  `valid_profile_id`; `save_mcp` with `"profile1"` is refused with "not an MCP entry".
- `debug_shows_names_only`: `format!("{:?}")` of secrets with value `fake-token-1234` contains the
  names and not the value.

`crates/peroun-secrets/tests/mcp_env_bin.rs` (`env!("CARGO_BIN_EXE_peroun-mcp-env")` with a test
store file; the child program is the platform shell run by the test, `sh -c` on Unix and
`cmd /C` on Windows):

- `run_passes_saved_env`: an entry with `FAKE_SECRET=fake-token-1234`; `run <entry> -- <a program
  that prints FAKE_SECRET>` prints `fake-token-1234`.
- `run_missing_entry_fails_without_values`: exit 1, stderr "no secrets saved for this server".
- `run_forwards_exit_code`: the child exits 7 → the helper exits 7.
- `headers_prints_json`: `{"Authorization":"Bearer fake-token-1234"}` and a newline.
- `headers_missing_entry_fails`: exit 1; an invalid id exits 2 with "invalid entry id".

`crates/peroun-cli/tests/mcp_spec.rs`:

- `stdio_without_env_is_plain`: exact JSON as above.
- `stdio_with_env_uses_wrapper`: with helper `/opt/p/peroun-mcp-env` and entry
  `mcp-0123456789abcdef01234567`, `args == ["run","mcp-…","--","npx","-y","srv"]`.
- `http_with_headers_uses_helper`: `headersHelper == "\"/opt/p/peroun-mcp-env\" headers mcp-…"`;
  a helper path with a space is quoted the same way.
- `json_never_holds_values`: for every variant, the JSON has no `env` and no `headers` key, and
  `CliCommand::mcp_add_json` accepts it.
- `spec_validation`: one failing case per rule above, each with its exact message.
- `paste_json_split`: a stdio object with `env` and an http object with `headers` split into the
  spec and the secrets; an unknown key and a JSON array are refused with their messages.

`xtask/tests/bundle_helpers.rs`:

- `bundle_stages_mcp_helper`: `HELPERS` holds both names, and `tauri.release.conf.json` lists
  `../../target/bundle-prep/<name>` in `externalBin` for each.

## Rulings

- No value is ever logged, printed to stderr, or put in an error string.
- `peroun-key` is unchanged.

## Steps

- [x] Shapes section confirmed by P3-S1.
- [ ] Tests written blind and failing.
- [ ] Entry functions, helper binary, JSON builder, bundling, ADR.
- [ ] `cargo xtask check` passes.
