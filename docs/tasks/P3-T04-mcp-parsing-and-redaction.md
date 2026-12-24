---
id: P3-T04
title: "MCP parsing and redaction"
plan: plan-3-plugins-and-mcp
status: planned
depends_on: [P3-T02]
test_commit: null
feat_commit: null
---

# P3-T04: MCP parsing and redaction

Tolerant parsers for the agent's MCP list and server details. They keep the names of environment
variables and headers, never their values, and hide user info, query values and token-shaped
arguments, so nothing secret can reach the UI.

**Files:** `crates/peroun-cli/src/mcp.rs`; Tests: `crates/peroun-cli/tests/mcp.rs`, reading
`fixtures/cli/` and `fixtures/cli/EXPECTED.md` (P3-S1).

## Interfaces

```rust
// every type: #[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
//             #[serde(rename_all = "camelCase")]
pub const MASK: &str = "•••";
pub enum McpStatus { Connected, Failed, NeedsAuth, Pending, Disabled, NotChecked, Unknown }
pub enum Transport { Stdio, Http, Sse, Other }
pub enum McpScope { User, Project, Local, Managed, Plugin, Other }
pub struct McpServer {
    pub name: String,
    pub transport: Transport,
    pub target: String,            // redacted program line or URL
    pub status: McpStatus,
    pub detail: Option<String>,    // the cleaned status text, at most 300 bytes
    pub scope: Option<McpScope>,   // when the list shows it
    pub read_only: bool,           // a plugin's or a managed server
}
pub struct McpList { pub servers: Vec<McpServer>, pub skipped: usize }
pub struct McpServerDetails {
    pub name: String,
    pub scope: McpScope,
    pub transport: Transport,
    pub command: Option<String>,   // the real program, also behind Peroun's wrapper
    pub args: Vec<String>,         // redacted
    pub url: Option<String>,       // redacted
    pub env_names: Vec<String>,
    pub header_names: Vec<String>,
    pub keychain_entry: Option<String>, // set when Peroun's helper holds the values
    pub status: Option<McpStatus>,
    pub read_only: bool,
}
pub fn parse_mcp_list(stdout: &str) -> McpList;
pub fn parse_mcp_get(stdout: &str) -> Option<McpServerDetails>;
pub fn status_from_text(text: &str) -> McpStatus;
pub fn redact_url(url: &str) -> String;
pub fn redact_args(args: &[String]) -> Vec<String>;
```

## Behaviour

- **Values are never copied.** When a line holds a name and a value (environment `NAME=value`,
  header `Name: value`), the parser slices out the name only; no field, temporary kept in a
  struct, or error ever holds the value.
- **Status words**, matched on the cleaned, lower-cased text, first match wins: `fail` or `error`
  → `Failed`; `auth`, `sign in`, `log in`, `login` → `NeedsAuth`; `not checked`, `untrusted`,
  `not trusted`, `skipped` → `NotChecked`; `disabled`, `turned off` → `Disabled`; `pending`,
  `connecting`, `starting` → `Pending`; `connected` or `✓` → `Connected`; otherwise `Unknown`.
- **`redact_url`:** for `scheme://[userinfo@]host…`: user info becomes `•••@`; each query pair
  `k=v` becomes `k=•••` (a key with no value is kept); the fragment is dropped; scheme, host, port
  and path are kept. A string that is not such a URL goes through the argument rules instead.
- **`redact_args`**, per argument:
  1. `--name=value` or `-name=value` where the lower-cased name contains `token`, `key`, `secret`,
     `pass`, `auth`, `bearer` or `cred` → `--name=•••` (the dashes as given);
  2. an argument after such a flag (one without `=`) that does not start with `-` → `•••`;
  3. `NAME=value` with `NAME` matching `[A-Za-z_][A-Za-z0-9_]*` → `NAME=•••`;
  4. starting (any case) with `bearer` and a space, `sk-`, `ghp_`, `gho_`, `github_pat_`, `xox`,
     `glpat-` or `akia` → `•••`;
  5. 32 or more characters, all in `[A-Za-z0-9_+=-]`, with at least one letter and one digit →
     `•••`;
  6. an `http://` or `https://` argument → `redact_url`;
  7. anything else unchanged.
- **Wrapper.** When the command's file name, without `.exe` and compared case-insensitively, is
  `peroun-mcp-env`, and the arguments are `run <entry> -- <program> [args…]` with `<entry>` passing
  `peroun_secrets::valid_profile_id`, then `keychain_entry = Some(entry)`, `command = <program>`,
  `args = redact_args([args…])`. For web servers, a headers-helper line naming
  `peroun-mcp-env headers <entry>` sets `keychain_entry` the same way.
- `read_only` is true for a name starting with `plugin:` and for scopes `Managed` and `Plugin`.
- Names pass `peroun_cli::command::Name::parse` or the line is skipped (`skipped` counts every
  non-empty line that is not a server line).
- Lengths: names `clean_line(_, 128)`; targets, commands and each argument `clean_line(_, 4096)`;
  at most 64 arguments, 64 environment names and 64 header names are kept.
- CRLF and trailing spaces are tolerated everywhere.

This crate already depends on `peroun-secrets` (P3-T02), for `valid_profile_id`; this task
changes no manifest.

## Shapes (provisional; P3-S1 replaces this section with the recorded shapes)

- `mcp list`: one server per line, `<name>: <target> - <status text>`. The name is the text before
  the first `": "`; the status text is after the last `" - "`. A target ending in `(HTTP)` or
  `(SSE)`, any case, sets the transport and the suffix is removed; `(stdio)` likewise; with no
  suffix, a target starting with `http://` or `https://` is `Http`, anything else `Stdio`. Web
  targets go through `redact_url`; program targets are split on whitespace, the first word kept
  and the rest passed through `redact_args`, then joined with single spaces. Banner and blank lines
  are skipped. The list shows no scope, so `scope` is `None`, except `Plugin` for names starting
  with `plugin:`.
- `mcp get <name>`: the first non-empty line is `<name>:`; then indented `Key: value` lines:
  `Scope` (contains `user`, `project`, `local`, `managed` or `enterprise`, `plugin`; else `Other`),
  `Status`, `Type` (`stdio`, `http`, `sse`), `Command`, `Args` (split on whitespace), `URL`;
  `Environment:` and `Headers:` start blocks of more deeply indented `NAME=value` and
  `Name: value` lines.

## Tests

- `list_fixture_parses`: `mcp-list.txt` gives the names, transports, statuses, read-only flags
  and targets in `EXPECTED.md`, in order.
- `status_words_mapped`: one example per rule above, plus `"✓ Connected"`, `"! Needs
  authentication"`, `"Not checked (untrusted folder)"`, `"???"` → `Unknown`.
- `failed_wins_over_connected`: `"✗ Failed to connect"` → `Failed`.
- `transport_from_suffix`: `"https://x.invalid/mcp (HTTP)"` → Http, target without the suffix;
  `"(SSE)"` → Sse; `"node server.js"` → Stdio; `"https://x.invalid"` with no suffix → Http.
- `list_ignores_banner_and_blank_lines`: a banner, blank lines and one valid line → one server,
  `skipped == 1`.
- `get_stdio_fixture_parses`: `mcp-get-stdio.txt` gives scope, command, args, environment names and
  status from `EXPECTED.md`.
- `get_http_fixture_parses`: `mcp-get-http.txt` gives the redacted URL and header names from
  `EXPECTED.md`.
- `values_never_kept`: for both `get` fixtures and an inline case
  (`Environment:\n    API_KEY=fake-token-1234`), no secret listed in `EXPECTED.md` (and not
  `fake-token-1234`) appears in `format!("{:?}")` or `serde_json::to_string` of the result.
- `redact_url_hides_userinfo_query_fragment`:
  `https://user:pw@h.invalid:8443/p?token=abc&x#frag` → `https://•••@h.invalid:8443/p?token=•••&x`.
- `redact_args_masks_secret_flags`: `["--token","abc","--api-key=xyz","--verbose","-p","8080",
  "API_KEY=abc"]` → `["--token","•••","--api-key=•••","--verbose","-p","8080","API_KEY=•••"]`.
- `redact_args_masks_token_shapes`: `ghp_abc`, `sk-abc`, `Bearer abc`, a 40-character
  `[A-Za-z0-9]` string with digits → `•••`; `/usr/local/bin/server`, `server.js`, `-y` unchanged.
- `wrapper_recognised`: `mcp-get-wrapper.txt` → `keychain_entry` and the real command from
  `EXPECTED.md`; a command named `peroun-mcp-env.exe` in another case is recognised too; a wrapper
  with an invalid entry id is shown as is, with `keychain_entry == None`.
- `crlf_tolerated`: each fixture with `\r\n` line ends parses to the same result.
- `never_panics_on_noise`: 1,000 byte strings from a fixed-seed generator written in the test, fed
  through `String::from_utf8_lossy` to both parsers and to both redactors: no panic.

## Rulings

- Redaction is applied in this crate, before any value leaves it. The host never re-parses CLI
  output.
- No regex dependency; hand-written scanning.

## Steps

- [ ] Shapes section confirmed or replaced by P3-S1.
- [ ] Tests written blind and failing.
- [ ] Parsers and redactors implemented.
- [ ] `cargo xtask check` passes.
